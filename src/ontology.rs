use crate::{bucket, store};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntityInput {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub summary: Option<String>,
    pub metadata: Option<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EdgeInput {
    pub from_entity_id: i64,
    pub to_entity_id: i64,
    pub relation: String,
    pub confidence: Option<f64>,
    pub evidence_event_id: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventEntityLink {
    pub event_id: i64,
    pub entity_id: i64,
    pub role: Option<String>,
    pub confidence: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommitmentInput {
    pub statement: String,
    pub direction: Option<String>,
    pub counterparty_entity_id: Option<i64>,
    pub project_entity_id: Option<i64>,
    pub due_at: Option<i64>,
    pub confidence: Option<f64>,
    pub source_event_id: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct BootstrapSummary {
    pub entities_upserted: usize,
    pub event_links_created: usize,
}

fn normalized_name(name: &str) -> String {
    name.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn canonical_key(kind: &str, name: &str) -> String {
    format!("{}:{}", kind.trim().to_lowercase(), normalized_name(name))
}

fn checked_text<'a>(field: &str, value: &'a str, limit: usize) -> Result<&'a str> {
    let value = value.trim();
    ensure!(
        (1..=limit).contains(&value.chars().count()) && !value.contains('\0'),
        "Invalid {field}"
    );
    Ok(value)
}

fn confidence(value: Option<f64>) -> Result<f64> {
    let value = value.unwrap_or(1.0);
    ensure!((0.0..=1.0).contains(&value), "Invalid confidence");
    Ok(value)
}

pub fn upsert_entity(db: &mut Connection, input: &EntityInput) -> Result<i64> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = write_entity(&tx, input, false)?;
    tx.commit()?;
    Ok(id)
}

fn write_entity(db: &Connection, input: &EntityInput, bootstrap: bool) -> Result<i64> {
    let kind = input.kind.trim().to_lowercase();
    ensure!(
        matches!(
            kind.as_str(),
            "person"
                | "project"
                | "organization"
                | "topic"
                | "place"
                | "account"
                | "tool"
                | "other"
        ),
        "Invalid entity kind"
    );
    let name = checked_text("entity name", &input.name, 200)?;
    let key = canonical_key(&kind, name);
    let existing = db
        .prepare_cached("SELECT id, aliases_json, metadata_json FROM entity WHERE canonical_key=?")?
        .query_row([&key], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .optional()?;
    let (mut aliases, mut metadata): (Vec<String>, Map<String, Value>) = match &existing {
        Some((_, aliases, metadata)) => (
            serde_json::from_str(aliases)?,
            serde_json::from_str(metadata)?,
        ),
        None => (Vec::new(), Map::new()),
    };
    let mut seen: HashSet<_> = aliases.iter().map(|a| a.to_lowercase()).collect();
    for alias in &input.aliases {
        let alias = alias.trim();
        if !alias.is_empty() && seen.insert(alias.to_lowercase()) {
            aliases.push(alias.to_owned());
        }
    }
    if let Some(extra) = &input.metadata {
        metadata.extend(
            extra
                .as_object()
                .context("Metadata must be an object")?
                .clone(),
        );
    }
    let summary = input
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let aliases = serde_json::to_string(&aliases)?;
    let metadata = serde_json::to_string(&metadata)?;
    if let Some((id, _, previous)) = existing {
        // A repeat extraction must leave timestamps and hand-edited fields alone.
        if !bootstrap || previous != metadata {
            db.prepare_cached(
                "UPDATE entity SET aliases_json=?, summary=coalesce(?,summary),
                 metadata_json=?, updated_at=unixepoch() WHERE id=?",
            )?
            .execute(params![aliases, summary, metadata, id])?;
        }
        return Ok(id);
    }
    Ok(db
        .prepare_cached(
            "INSERT INTO entity(kind,name,canonical_key,aliases_json,summary,metadata_json)
         VALUES(?,?,?,?,?,?) RETURNING id",
        )?
        .query_row(
            params![
                kind,
                name,
                key,
                aliases,
                summary.unwrap_or_default(),
                metadata
            ],
            |r| r.get(0),
        )?)
}

pub fn list_entities(
    db: &Connection,
    kind: Option<&str>,
    query: Option<&str>,
    limit: i64,
) -> Result<Vec<Value>> {
    let mut stmt = db.prepare(
        "SELECT * FROM entity WHERE ?1 IS NULL OR kind=?1 ORDER BY name COLLATE NOCASE, id",
    )?;
    let mut rows = stmt.query([kind])?;
    let query = query.unwrap_or_default().trim().to_lowercase();
    let mut results = Vec::new();
    while results.len() < limit.max(0) as usize {
        let Some(row) = rows.next()? else { break };
        // SQLite's built-in lower() and NOCASE only fold ASCII.
        if !query.is_empty()
            && ![
                row.get_ref("name")?.as_str()?,
                row.get_ref("aliases_json")?.as_str()?,
                row.get_ref("summary")?.as_str()?,
            ]
            .iter()
            .any(|text| text.to_lowercase().contains(&query))
        {
            continue;
        }
        results.push(entity_json(db, row)?);
    }
    Ok(results)
}

fn entity_json(db: &Connection, row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let id: i64 = row.get("id")?;
    let (events, open) = db
        .prepare_cached(
            "SELECT (SELECT count(DISTINCT event_id) FROM event_entity WHERE entity_id=?1),
                (SELECT count(*) FROM commitment WHERE status='open'
                 AND (counterparty_entity_id=?1 OR project_entity_id=?1))",
        )?
        .query_row([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
    Ok(json!({
        "id": id, "kind": row.get::<_, String>("kind")?, "name": row.get::<_, String>("name")?,
        "canonical_key": row.get::<_, String>("canonical_key")?,
        "aliases": row.get::<_, Value>("aliases_json")?, "metadata": row.get::<_, Value>("metadata_json")?,
        "summary": row.get::<_, String>("summary")?, "created_at": row.get::<_, i64>("created_at")?,
        "updated_at": row.get::<_, i64>("updated_at")?, "event_count": events, "open_commitments": open
    }))
}

fn resolve_entity(db: &Connection, lookup: &str) -> Result<Option<i64>> {
    let lookup = lookup.trim();
    if let Some(id) = db
        .query_row(
            "SELECT id FROM entity WHERE id=?1 OR canonical_key=?2 ORDER BY id=?1 DESC LIMIT 1",
            params![lookup.parse::<i64>().ok(), lookup],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(Some(id));
    }
    let name = normalized_name(lookup);
    let mut stmt = db.prepare("SELECT id, name, aliases_json FROM entity ORDER BY id")?;
    let mut rows = stmt.query([])?;
    let mut alias = None;
    while let Some(row) = rows.next()? {
        if normalized_name(row.get_ref(1)?.as_str()?) == name {
            return Ok(Some(row.get(0)?));
        }
        if alias.is_none()
            && serde_json::from_str::<Vec<String>>(row.get_ref(2)?.as_str()?)?
                .iter()
                .any(|a| normalized_name(a) == name)
        {
            alias = Some(row.get(0)?);
        }
    }
    Ok(alias)
}

pub fn get_entity(db: &Connection, id_or_name: &str) -> Result<Option<Value>> {
    let Some(id) = resolve_entity(db, id_or_name)? else {
        return Ok(None);
    };
    let entity = db.query_row("SELECT * FROM entity WHERE id=?", [id], |r| {
        entity_json(db, r)
    })?;
    let outgoing = store::rows(db,
        "SELECT edge.*, e.name AS to_name FROM entity_edge edge JOIN entity e ON e.id=edge.to_entity_id
         WHERE edge.from_entity_id=? ORDER BY edge.id", [id])?;
    let incoming = store::rows(db,
        "SELECT edge.*, e.name AS from_name FROM entity_edge edge JOIN entity e ON e.id=edge.from_entity_id
         WHERE edge.to_entity_id=? ORDER BY edge.id", [id])?;
    let mut events = bucket::event_rows(
        db,
        "SELECT e.*, json_group_object(l.role, l.confidence ORDER BY l.role) AS roles
         FROM event_entity l JOIN event e ON e.id=l.event_id WHERE l.entity_id=?
         GROUP BY l.event_id ORDER BY e.occurred_at DESC, e.id DESC LIMIT 25",
        [id],
    )?;
    for event in &mut events {
        event["roles"] =
            serde_json::from_str(event["roles"].as_str().context("Missing event roles")?)?;
    }
    Ok(Some(json!({
        "entity": entity, "outgoing_edges": outgoing, "incoming_edges": incoming,
        "recent_events": events, "commitments": list_commitments(db, None, Some(id), i64::MAX)?
    })))
}

pub fn link_entities(db: &mut Connection, input: &EdgeInput) -> Result<i64> {
    ensure!(
        input.from_entity_id != input.to_entity_id,
        "Cannot link an entity to itself"
    );
    let relation = checked_text("relation", &input.relation, 80)?;
    Ok(db.query_row(
        "INSERT INTO entity_edge(from_entity_id,to_entity_id,relation,confidence,evidence_event_id,notes)
         VALUES(?,?,?,?,?,?) ON CONFLICT(from_entity_id,to_entity_id,relation) DO UPDATE SET
         confidence=excluded.confidence, evidence_event_id=excluded.evidence_event_id, notes=excluded.notes
         RETURNING id",
        params![input.from_entity_id, input.to_entity_id, relation, confidence(input.confidence)?,
            input.evidence_event_id, input.notes.as_deref().unwrap_or_default()], |r| r.get(0)
    )?)
}

pub fn link_event_entity(db: &mut Connection, input: &EventEntityLink) -> Result<()> {
    let role = checked_text("role", input.role.as_deref().unwrap_or("mentions"), 64)?;
    db.execute(
        "INSERT INTO event_entity(event_id,entity_id,role,confidence) VALUES(?,?,?,?)
         ON CONFLICT(event_id,entity_id,role) DO UPDATE SET confidence=excluded.confidence",
        params![
            input.event_id,
            input.entity_id,
            role,
            confidence(input.confidence)?
        ],
    )?;
    Ok(())
}

pub fn record_commitment(db: &mut Connection, input: &CommitmentInput) -> Result<i64> {
    let statement = checked_text("statement", &input.statement, 600)?;
    let direction = input.direction.as_deref().unwrap_or("outbound");
    ensure!(
        matches!(direction, "outbound" | "inbound" | "mutual"),
        "Invalid direction"
    );
    Ok(db.query_row(
        "INSERT INTO commitment(statement,direction,counterparty_entity_id,project_entity_id,
         due_at,confidence,source_event_id,notes) VALUES(?,?,?,?,?,?,?,?) RETURNING id",
        params![
            statement,
            direction,
            input.counterparty_entity_id,
            input.project_entity_id,
            input.due_at,
            confidence(input.confidence)?,
            input.source_event_id,
            input.notes.as_deref().unwrap_or_default()
        ],
        |r| r.get(0),
    )?)
}

pub fn update_commitment_status(
    db: &mut Connection,
    id: i64,
    status: &str,
    notes: Option<&str>,
) -> Result<Value> {
    ensure!(
        matches!(status, "open" | "done" | "cancelled" | "expired"),
        "Invalid status"
    );
    store::rows(
        db,
        "UPDATE commitment SET status=?, notes=coalesce(?,notes), updated_at=unixepoch()
         WHERE id=? RETURNING *",
        params![status, notes, id],
    )?
    .pop()
    .context("Unknown commitment")
}

pub fn list_commitments(
    db: &Connection,
    status: Option<&str>,
    entity_id: Option<i64>,
    limit: i64,
) -> Result<Vec<Value>> {
    store::rows(db,
        "SELECT c.*, person.name AS counterparty_name, project.name AS project_name
         FROM commitment c LEFT JOIN entity person ON c.counterparty_entity_id=person.id
         LEFT JOIN entity project ON c.project_entity_id=project.id
         WHERE (?1 IS NULL OR c.status=?1) AND (?2 IS NULL OR c.counterparty_entity_id=?2 OR c.project_entity_id=?2)
         ORDER BY c.due_at ASC NULLS LAST, c.updated_at DESC, c.id DESC LIMIT ?3",
        params![status, entity_id, limit.max(0)])
}

fn title_link(source: &str, kind: &str) -> Option<(&'static str, &'static str)> {
    match (source, kind) {
        ("mac_activity", "active") => Some(("tool", "uses_tool")),
        ("chrome", "browsing_hour") => Some(("tool", "visited")),
        ("git", _) => Some(("project", "repository")),
        _ => None,
    }
}

fn seed_entities(db: &Connection) -> Result<usize> {
    let mut keys = HashSet::new();
    let mut stmt = db.prepare(
        "SELECT '' AS source, '' AS kind, name AS title FROM project
         UNION SELECT source, kind, title FROM event WHERE source IN ('mac_activity','chrome','git')
         ORDER BY source, kind, title",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let source = row.get_ref(0)?.as_str()?;
        let kind = if source.is_empty() {
            "project"
        } else if let Some((kind, _)) = title_link(source, row.get_ref(1)?.as_str()?) {
            kind
        } else {
            continue;
        };
        let name = row.get_ref(2)?.as_str()?.trim();
        if checked_text("title", name, 200).is_err() || !keys.insert(canonical_key(kind, name)) {
            continue;
        }
        write_entity(
            db,
            &EntityInput {
                kind: kind.into(),
                name: name.into(),
                metadata: (kind == "tool").then(|| json!({"origin": source})),
                ..Default::default()
            },
            true,
        )?;
    }
    Ok(keys.len())
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn first_word(text: &str) -> &str {
    text.split_once(|c| !word_char(c))
        .map_or(text, |(word, _)| word)
}

// Index names by their first word so each event needs one scan regardless of repo count.
#[derive(Default)]
struct MentionIndex(HashMap<String, Vec<(i64, String)>>);

impl MentionIndex {
    fn add(&mut self, id: i64, name: &str) {
        let name = normalized_name(name);
        if name.chars().count() >= 3 {
            self.0
                .entry(first_word(&name).to_owned())
                .or_default()
                .push((id, name));
        }
    }

    fn collect(&self, text: &str, matches: &mut BTreeSet<i64>) {
        let text = normalized_name(text);
        let mut boundary = true;
        for (i, c) in text.char_indices() {
            if boundary {
                let rest = &text[i..];
                if let Some(candidates) = self.0.get(first_word(rest)) {
                    for (id, name) in candidates {
                        if rest
                            .strip_prefix(name)
                            .is_some_and(|tail| !tail.starts_with(word_char))
                        {
                            matches.insert(*id);
                        }
                    }
                }
            }
            boundary = !word_char(c);
        }
    }
}

/// Counts distinct canonical seeds processed and only newly inserted event links.
pub fn bootstrap_from_bucket(db: &mut Connection) -> Result<BootstrapSummary> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let entities_upserted = seed_entities(&tx)?;
    let event_links_created = link_bucket_events(&tx)?;
    tx.commit()?;
    Ok(BootstrapSummary {
        entities_upserted,
        event_links_created,
    })
}

fn link_bucket_events(db: &Connection) -> Result<usize> {
    let mut ids = HashMap::new();
    let mut names = MentionIndex::default();
    let mut entities = db.prepare(
        "SELECT id, kind, canonical_key, name FROM entity WHERE kind IN ('project','person','tool')"
    )?;
    let mut rows = entities.query([])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let name = row.get_ref(3)?.as_str()?;
        if row.get_ref(1)?.as_str()? != "tool" {
            names.add(id, name);
        }
        ids.insert(row.get::<_, String>(2)?, id);
    }
    let mut insert = db.prepare(
        "INSERT INTO event_entity(event_id,entity_id,role) VALUES(?,?,?)
         ON CONFLICT(event_id,entity_id,role) DO NOTHING",
    )?;
    let mut events = db.prepare(
        "SELECT id, source, kind, title, body,
            CASE WHEN source IN ('gotham_task','gotham_calendar') AND json_valid(payload_json)
                 AND json_type(payload_json, '$.project')='text' THEN json_extract(payload_json, '$.project') END
         FROM event ORDER BY id"
    )?;
    let mut rows = events.query([])?;
    let mut created = 0;
    while let Some(row) = rows.next()? {
        let event: i64 = row.get(0)?;
        let title = row.get_ref(3)?.as_str()?;
        let direct = if let Some(project) = row.get_ref(5)?.as_str_or_null()? {
            Some(("project", project, "project"))
        } else {
            title_link(row.get_ref(1)?.as_str()?, row.get_ref(2)?.as_str()?)
                .map(|(kind, role)| (kind, title, role))
        };
        if let Some((kind, name, role)) = direct
            && let Some(id) = ids.get(&canonical_key(kind, name))
        {
            created += insert.execute(params![event, id, role])?;
        }
        let mut matches = BTreeSet::new();
        names.collect(title, &mut matches);
        names.collect(row.get_ref(4)?.as_str()?, &mut matches);
        for id in matches {
            created += insert.execute(params![event, id, "mentions"])?;
        }
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn database() -> Result<Connection> {
        store::open(Path::new(":memory:"))
    }

    fn entity(db: &mut Connection, kind: &str, name: &str) -> Result<i64> {
        upsert_entity(
            db,
            &EntityInput {
                kind: kind.into(),
                name: name.into(),
                ..Default::default()
            },
        )
    }

    #[test]
    fn canonical_entities_merge_and_resolve_without_losing_details() -> Result<()> {
        let mut db = database()?;
        let key = canonical_key(" Person ", "  Zoë\t   Green ");
        assert_eq!(key, "person:zoë green");
        let mut input: EntityInput = serde_json::from_value(json!({
            "kind":"person", "name":" Zoë Green ", "summary":"Designer",
            "metadata":{"city":"Cork", "team":"A"}
        }))?;
        input.aliases = vec![" ZG ".into(), "zg".into(), "".into()];
        let id = upsert_entity(&mut db, &input)?;
        input.name = "ZOË   green".into();
        input.aliases = vec!["zG".into(), "Zed".into()];
        input.summary = Some("  ".into());
        input.metadata = Some(json!({"city":"Dublin", "active":true}));
        assert_eq!(upsert_entity(&mut db, &input)?, id);
        for lookup in [&id.to_string(), &key, "ZOË GREEN", "zg", "zED"] {
            let dossier = get_entity(&db, lookup)?.unwrap();
            let person = &dossier["entity"];
            assert_eq!(person["id"], id);
            assert_eq!(person["name"], "Zoë Green");
            assert_eq!(person["aliases"], json!(["ZG", "Zed"]));
            assert_eq!(person["summary"], "Designer");
            assert_eq!(
                person["metadata"],
                json!({"city":"Dublin","team":"A","active":true})
            );
        }
        assert!(get_entity(&db, "Ze")?.is_none());
        for query in ["OË", "ZeD", "SIGN"] {
            assert_eq!(
                list_entities(&db, Some("person"), Some(query), 10)?[0]["id"],
                id
            );
        }
        assert!(list_entities(&db, Some("project"), None, 10)?.is_empty());
        assert!(list_entities(&db, None, Some("%"), 10)?.is_empty());
        input.summary = Some("Engineer".into());
        input.metadata = None;
        upsert_entity(&mut db, &input)?;
        let other = entity(&mut db, "project", "ZG")?;
        assert_eq!(get_entity(&db, "zg")?.unwrap()["entity"]["id"], other);
        let people = list_entities(&db, Some("person"), None, 10)?;
        assert_eq!(people.len(), 1);
        assert_eq!(people[0]["summary"], "Engineer");
        assert_eq!(people[0]["metadata"]["city"], "Dublin");
        Ok(())
    }

    #[test]
    fn edges_and_mentions_are_directed_and_keep_distinct_recent_events() -> Result<()> {
        let mut db = database()?;
        let person = entity(&mut db, "person", "Sam")?;
        let project = entity(&mut db, "project", "Atlas")?;
        db.execute_batch(
            "WITH RECURSIVE seq(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM seq WHERE i<26)
            INSERT INTO event(source, kind, occurred_at) SELECT 'notes', 'entry', 27-i FROM seq;
            INSERT INTO event_entity(event_id, entity_id) SELECT id, 1 FROM event;",
        )?;
        let mut edge = EdgeInput {
            from_entity_id: person,
            to_entity_id: project,
            relation: "owns".into(),
            evidence_event_id: Some(1),
            ..Default::default()
        };
        let id = link_entities(&mut db, &edge)?;
        edge.confidence = Some(0.75);
        edge.notes = Some("Confirmed".into());
        assert_eq!(link_entities(&mut db, &edge)?, id);
        let mut link = EventEntityLink {
            event_id: 1,
            entity_id: person,
            ..Default::default()
        };
        link_event_entity(&mut db, &link)?;
        link.confidence = Some(0.4);
        link_event_entity(&mut db, &link)?;
        link.role = Some("author".into());
        link.confidence = None;
        link_event_entity(&mut db, &link)?;

        let sam = get_entity(&db, "Sam")?.unwrap();
        assert_eq!(sam["outgoing_edges"].as_array().unwrap().len(), 1);
        assert_eq!(sam["outgoing_edges"][0]["to_name"], "Atlas");
        assert_eq!(sam["outgoing_edges"][0]["confidence"], 0.75);
        assert_eq!(sam["incoming_edges"], json!([]));
        assert_eq!(sam["entity"]["event_count"], 26);
        let events = sam["recent_events"].as_array().unwrap();
        assert_eq!(events.len(), 25);
        assert_eq!(events[0]["id"], 1);
        assert_eq!(events[0]["payload"], json!({}));
        assert_eq!(events[0]["roles"], json!({"mentions":0.4,"author":1.0}));
        assert_eq!(events[24]["id"], 25);
        db.execute("DELETE FROM event WHERE id=1", [])?;
        let atlas = get_entity(&db, "Atlas")?.unwrap();
        assert_eq!(atlas["incoming_edges"][0]["from_name"], "Sam");
        assert_eq!(atlas["incoming_edges"][0]["notes"], "Confirmed");
        assert!(atlas["incoming_edges"][0]["evidence_event_id"].is_null());
        assert_eq!(
            list_entities(&db, Some("person"), None, 1)?[0]["event_count"],
            25
        );
        db.execute("DELETE FROM entity WHERE id=?", [person])?;
        assert_eq!(
            get_entity(&db, "Atlas")?.unwrap()["incoming_edges"],
            json!([])
        );
        Ok(())
    }

    #[test]
    fn commitments_sort_filter_and_retain_notes_across_transitions() -> Result<()> {
        let mut db = database()?;
        let person = entity(&mut db, "person", "Sam")?;
        let project = entity(&mut db, "project", "Atlas")?;
        let mut input = CommitmentInput {
            statement: "Share the draft".into(),
            counterparty_entity_id: Some(person),
            project_entity_id: Some(project),
            ..Default::default()
        };
        let undated = record_commitment(&mut db, &input)?;
        input.direction = Some("inbound".into());
        input.due_at = Some(100);
        input.project_entity_id = None;
        input.statement = "Check comments".into();
        let later = record_commitment(&mut db, &input)?;
        input.due_at = Some(10);
        input.statement = "Send plan".into();
        input.counterparty_entity_id = None;
        let first = record_commitment(&mut db, &input)?;
        let all = list_commitments(&db, None, None, 10)?;
        assert_eq!(
            all.iter()
                .map(|x| x["id"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [first, later, undated]
        );
        assert_eq!(all[2]["counterparty_name"], "Sam");
        assert_eq!(all[2]["project_name"], "Atlas");
        assert_eq!(all[2]["direction"], "outbound");
        assert_eq!(all[2]["confidence"], 1.0);
        assert_eq!(all[2]["status"], "open");
        assert_eq!(list_commitments(&db, None, Some(project), 10)?.len(), 1);
        assert_eq!(
            list_entities(&db, Some("person"), None, 10)?[0]["open_commitments"],
            2
        );
        let done = update_commitment_status(&mut db, undated, "done", Some("Sent"))?;
        assert_eq!(done["notes"], "Sent");
        assert_eq!(
            list_commitments(&db, Some("done"), Some(person), 10)?[0]["id"],
            undated
        );
        let sam = get_entity(&db, "Sam")?.unwrap();
        assert_eq!(sam["entity"]["open_commitments"], 1);
        assert_eq!(sam["commitments"].as_array().unwrap().len(), 2);
        assert_eq!(
            list_commitments(&db, Some("open"), Some(person), 10)?[0]["id"],
            later
        );
        assert_eq!(list_commitments(&db, Some("open"), None, 1)?.len(), 1);
        for status in ["open", "expired", "cancelled"] {
            let row = update_commitment_status(&mut db, undated, status, None)?;
            assert_eq!(row["status"], status);
            assert_eq!(row["notes"], "Sent");
        }
        assert!(update_commitment_status(&mut db, undated, "unknown", None).is_err());
        assert!(update_commitment_status(&mut db, 999, "open", None).is_err());
        Ok(())
    }

    #[test]
    fn rejects_invalid_inputs_and_dangling_links() -> Result<()> {
        let mut db = database()?;
        assert!(entity(&mut db, "planet", "Mars").is_err());
        assert!(entity(&mut db, "place", "  ").is_err());
        assert!(entity(&mut db, "person", &"ä".repeat(201)).is_err());
        assert!(
            upsert_entity(
                &mut db,
                &EntityInput {
                    kind: "person".into(),
                    name: "Jo".into(),
                    metadata: Some(json!([])),
                    ..Default::default()
                }
            )
            .is_err()
        );
        let a = entity(&mut db, "person", &"ä".repeat(200))?;
        let b = entity(&mut db, "person", "Jo")?;
        db.execute(
            "INSERT INTO event(source, kind, occurred_at) VALUES('notes','entry',1)",
            [],
        )?;
        let mut edge = EdgeInput {
            from_entity_id: a,
            to_entity_id: a,
            relation: "knows".into(),
            ..Default::default()
        };
        assert!(link_entities(&mut db, &edge).is_err());
        edge.to_entity_id = b;
        let mut link = EventEntityLink {
            event_id: 1,
            entity_id: a,
            ..Default::default()
        };
        let mut claim = CommitmentInput {
            statement: "Do it".into(),
            ..Default::default()
        };
        for invalid in [-0.01, 1.01, f64::NAN] {
            edge.confidence = Some(invalid);
            link.confidence = Some(invalid);
            claim.confidence = Some(invalid);
            assert!(link_entities(&mut db, &edge).is_err());
            assert!(link_event_entity(&mut db, &link).is_err());
            assert!(record_commitment(&mut db, &claim).is_err());
        }
        edge.confidence = None;
        link.confidence = None;
        claim.confidence = None;
        for text in ["  ", &"x".repeat(601)] {
            edge.relation = text.into();
            link.role = Some(text.into());
            claim.statement = text.into();
            assert!(link_entities(&mut db, &edge).is_err());
            assert!(link_event_entity(&mut db, &link).is_err());
            assert!(record_commitment(&mut db, &claim).is_err());
        }
        claim.statement = "Do it".into();
        claim.direction = Some("unknown".into());
        assert!(record_commitment(&mut db, &claim).is_err());
        link.role = None;
        link.event_id = 999;
        assert!(link_event_entity(&mut db, &link).is_err());
        Ok(())
    }

    #[test]
    fn bootstrap_extracts_direct_roles_and_whole_names_once() -> Result<()> {
        let mut db = database()?;
        let sam = entity(&mut db, "person", "Sam")?;
        entity(&mut db, "person", "Jo")?;
        db.execute_batch(
            r#"INSERT INTO project(name) VALUES('My Project');
            INSERT INTO event(source,kind,title,body,payload_json,occurred_at) VALUES
            ('gotham_task','task','Ask SAM!','my project','{"project":"My   Project"}',1),
            ('gotham_calendar','work','Call','','{"project":"essOR"}',2),
            ('mac_activity','active','Editor','Samwise and Jo','{}',3),
            ('mac_activity','active','editor','_Sam xSam Sam7','{}',4),
            ('mac_activity','sleep','sleep','','{}',5),
            ('chrome','browsing_hour','example.org','','{}',6),
            ('chrome','tab','ignored','','{}',7),
            ('git','repo','Gotham','','{}',8),
            ('notes','entry','SAMUEL','(sam), GOTHAM.','{"project":"Essor"}',9),
            ('mac_activity','active','   ','','{}',10);"#,
        )?;
        let summary = bootstrap_from_bucket(&mut db)?;
        let projects: i64 = db.query_row("SELECT count(*) FROM project", [], |r| r.get(0))?;
        assert_eq!(summary.entities_upserted, projects as usize + 3);
        assert_eq!(list_entities(&db, Some("tool"), None, 100)?.len(), 2);
        let editor = get_entity(&db, "tool:editor")?.unwrap();
        assert_eq!(editor["entity"]["metadata"]["origin"], "mac_activity");
        let host = get_entity(&db, "example.org")?.unwrap();
        assert_eq!(host["entity"]["metadata"]["origin"], "chrome");
        assert_eq!(
            get_entity(&db, "project:gotham")?.unwrap()["entity"]["kind"],
            "project"
        );
        let links = store::rows(
            &db,
            "SELECT event_id, canonical_key, role FROM event_entity JOIN entity ON entity_id=id
             ORDER BY event_id, canonical_key, role",
            [],
        )?;
        let actual: Vec<_> = links
            .iter()
            .map(|l| json!([l["event_id"], l["canonical_key"], l["role"]]))
            .collect();
        assert_eq!(
            actual,
            [
                json!([1, "person:sam", "mentions"]),
                json!([1, "project:my project", "mentions"]),
                json!([1, "project:my project", "project"]),
                json!([2, "project:essor", "project"]),
                json!([3, "tool:editor", "uses_tool"]),
                json!([4, "tool:editor", "uses_tool"]),
                json!([6, "tool:example.org", "visited"]),
                json!([8, "project:gotham", "mentions"]),
                json!([8, "project:gotham", "repository"]),
                json!([9, "person:sam", "mentions"]),
                json!([9, "project:gotham", "mentions"])
            ]
        );
        assert_eq!(summary.event_links_created, links.len());
        link_event_entity(
            &mut db,
            &EventEntityLink {
                event_id: 1,
                entity_id: sam,
                confidence: Some(0.5),
                ..Default::default()
            },
        )?;
        db.execute("UPDATE entity SET updated_at=1", [])?;
        let before = db.total_changes();
        assert_eq!(bootstrap_from_bucket(&mut db)?.event_links_created, 0);
        assert_eq!(db.total_changes(), before);
        Ok(())
    }

    #[test]
    fn mentions_handle_overlaps_punctuation_and_unicode_boundaries() {
        let mut names = MentionIndex::default();
        names.add(1, "La La");
        names.add(2, "Éva");
        names.add(3, "C++");
        names.add(4, ".NET");
        names.add(5, "la la land");
        let mut matches = BTreeSet::new();
        names.collect("Bla la la land! (ÉVA) C++ and .NET.", &mut matches);
        assert_eq!(matches, BTreeSet::from([1, 2, 3, 4, 5]));
        matches.clear();
        names.collect("éÉva Éva猫 _éva C++17 foo.net", &mut matches);
        assert!(matches.is_empty());
    }

    #[test]
    fn failed_extraction_rolls_back_entities_and_links() -> Result<()> {
        let mut db = database()?;
        db.execute_batch(
            "INSERT INTO event(source,kind,title,occurred_at) VALUES('git','repo','Gotham',1);
            CREATE TRIGGER reject_mention BEFORE INSERT ON event_entity WHEN new.role='mentions'
            BEGIN SELECT raise(ABORT,'test failure'); END;",
        )?;
        assert!(bootstrap_from_bucket(&mut db).is_err());
        assert!(list_entities(&db, None, None, 10)?.is_empty());
        assert!(store::rows(&db, "SELECT * FROM event_entity", [])?.is_empty());
        Ok(())
    }
}
