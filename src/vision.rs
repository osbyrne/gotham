use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisionProvider {
    Gemini,
    OpenAi,
    Ollama,
}

impl VisionProvider {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
            Self::Ollama => "ollama",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VisionConfig {
    pub provider: VisionProvider,
    pub model: String,
    pub endpoint: String,
    pub api_key: Option<String>,
}

impl VisionConfig {
    pub fn from_env() -> Option<Self> {
        let explicit = std::env::var("GOTHAM_VISION_PROVIDER")
            .ok()
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty());

        if explicit.as_deref() == Some("none") {
            return None;
        }

        let model_override = std::env::var("GOTHAM_VISION_MODEL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let gemini_key = non_empty_env("GEMINI_API_KEY");
        let openai_key = non_empty_env("OPENAI_API_KEY");
        let vision_url = non_empty_env("GOTHAM_VISION_URL");
        let ollama_url =
            non_empty_env("GOTHAM_OLLAMA_URL").or_else(|| non_empty_env("OLLAMA_HOST"));

        match explicit.as_deref() {
            Some("gemini") => {
                let api_key = gemini_key?;
                let model = model_override.unwrap_or_else(|| "gemini-2.5-flash".into());
                let endpoint = format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
                );
                Some(Self {
                    provider: VisionProvider::Gemini,
                    model,
                    endpoint,
                    api_key: Some(api_key),
                })
            }
            Some("openai") => {
                if openai_key.is_none() && vision_url.is_none() {
                    return None;
                }
                let model = model_override.unwrap_or_else(|| "gpt-4o-mini".into());
                let endpoint = vision_url
                    .unwrap_or_else(|| "https://api.openai.com/v1/chat/completions".into());
                Some(Self {
                    provider: VisionProvider::OpenAi,
                    model,
                    endpoint,
                    api_key: openai_key,
                })
            }
            Some("ollama") => {
                let base = ollama_url.unwrap_or_else(|| "http://127.0.0.1:11434".into());
                let endpoint = ollama_chat_endpoint(&base);
                let model = model_override.unwrap_or_else(|| "gemma3:4b".into());
                Some(Self {
                    provider: VisionProvider::Ollama,
                    model,
                    endpoint,
                    api_key: None,
                })
            }
            Some(_) => None,
            None => {
                if let Some(api_key) = gemini_key {
                    let model = model_override.unwrap_or_else(|| "gemini-2.5-flash".into());
                    let endpoint = format!(
                        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
                    );
                    return Some(Self {
                        provider: VisionProvider::Gemini,
                        model,
                        endpoint,
                        api_key: Some(api_key),
                    });
                }
                if let Some(api_key) = openai_key {
                    let model = model_override.unwrap_or_else(|| "gpt-4o-mini".into());
                    let endpoint = vision_url
                        .unwrap_or_else(|| "https://api.openai.com/v1/chat/completions".into());
                    return Some(Self {
                        provider: VisionProvider::OpenAi,
                        model,
                        endpoint,
                        api_key: Some(api_key),
                    });
                }
                if let Some(base) = ollama_url {
                    let endpoint = ollama_chat_endpoint(&base);
                    let model = model_override.unwrap_or_else(|| "gemma3:4b".into());
                    return Some(Self {
                        provider: VisionProvider::Ollama,
                        model,
                        endpoint,
                        api_key: None,
                    });
                }
                None
            }
        }
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn ollama_chat_endpoint(base: &str) -> String {
    let trimmed = base.trim_end_matches('/');
    if trimmed.ends_with("/api/chat") {
        trimmed.to_string()
    } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        format!("{trimmed}/api/chat")
    } else {
        format!("http://{trimmed}/api/chat")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FoodItem {
    pub name: String,
    #[serde(default)]
    pub portion: String,
    #[serde(default)]
    pub calories_kcal: f64,
    #[serde(default)]
    pub protein_g: f64,
    #[serde(default)]
    pub carbs_g: f64,
    #[serde(default)]
    pub fat_g: f64,
    #[serde(default)]
    pub fiber_g: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NutritionEstimate {
    pub summary: String,
    #[serde(default = "default_confidence")]
    pub confidence: String,
    #[serde(default)]
    pub calories_kcal: f64,
    #[serde(default)]
    pub protein_g: f64,
    #[serde(default)]
    pub carbs_g: f64,
    #[serde(default)]
    pub fat_g: f64,
    #[serde(default)]
    pub fiber_g: f64,
    #[serde(default)]
    pub items: Vec<FoodItem>,
}

fn default_confidence() -> String {
    "medium".into()
}

fn build_prompt(note: &str, eaten_at: &str) -> String {
    let note_part = if note.trim().is_empty() {
        "No user note provided.".to_string()
    } else {
        format!("User note: {}", note.trim())
    };
    format!(
        "Identify what the user is eating in this meal photo (eaten at {eaten_at}) and estimate its nutrition. {note_part}\n\
         Return ONLY valid JSON with no markdown or extra commentary, matching this exact schema:\n\
         {{\"summary\": string, \"confidence\": \"low\"|\"medium\"|\"high\", \"calories_kcal\": number, \"protein_g\": number, \"carbs_g\": number, \"fat_g\": number, \"fiber_g\": number, \"items\": [{{\"name\": string, \"portion\": string, \"calories_kcal\": number, \"protein_g\": number, \"carbs_g\": number, \"fat_g\": number, \"fiber_g\": number}}]}}"
    )
}

pub async fn analyze_meal(
    config: &VisionConfig,
    image_bytes: &[u8],
    mime_type: &str,
    note: &str,
    eaten_at: &str,
) -> Result<NutritionEstimate> {
    let client = Client::builder().timeout(Duration::from_secs(45)).build()?;
    let b64 = STANDARD.encode(image_bytes);
    let prompt = build_prompt(note, eaten_at);

    let raw_text = match config.provider {
        VisionProvider::Gemini => {
            let api_key = config
                .api_key
                .as_deref()
                .ok_or_else(|| anyhow!("Missing GEMINI_API_KEY"))?;
            let body = json!({
                "contents": [{
                    "parts": [
                        { "text": prompt },
                        { "inline_data": { "mime_type": mime_type, "data": b64 } }
                    ]
                }],
                "generationConfig": {
                    "responseMimeType": "application/json",
                    "temperature": 0.2
                }
            });
            let res = client
                .post(&config.endpoint)
                .header("x-goog-api-key", api_key)
                .json(&body)
                .send()
                .await
                .context("Gemini request failed")?;
            if !res.status().is_success() {
                let status = res.status();
                let text = res.text().await.unwrap_or_default();
                bail!("Gemini returned {status}: {text}");
            }
            let payload: Value = res.json().await.context("Invalid Gemini response JSON")?;
            payload["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .ok_or_else(|| anyhow!("Missing text in Gemini response"))?
                .to_string()
        }
        VisionProvider::OpenAi => {
            let data_url = format!("data:{mime_type};base64,{b64}");
            let body = json!({
                "model": config.model,
                "messages": [{
                    "role": "user",
                    "content": [
                        { "type": "text", "text": prompt },
                        { "type": "image_url", "image_url": { "url": data_url } }
                    ]
                }],
                "temperature": 0.2
            });
            let mut req = client.post(&config.endpoint).json(&body);
            if let Some(key) = config.api_key.as_deref() {
                req = req.bearer_auth(key);
            }
            let res = req
                .send()
                .await
                .context("OpenAI-compatible request failed")?;
            if !res.status().is_success() {
                let status = res.status();
                let text = res.text().await.unwrap_or_default();
                bail!("Vision endpoint returned {status}: {text}");
            }
            let payload: Value = res.json().await.context("Invalid OpenAI response JSON")?;
            payload["choices"][0]["message"]["content"]
                .as_str()
                .ok_or_else(|| anyhow!("Missing message content in OpenAI response"))?
                .to_string()
        }
        VisionProvider::Ollama => {
            let body = json!({
                "model": config.model,
                "stream": false,
                "format": "json",
                "messages": [{
                    "role": "user",
                    "content": prompt,
                    "images": [b64]
                }]
            });
            let res = client
                .post(&config.endpoint)
                .json(&body)
                .send()
                .await
                .context("Ollama request failed")?;
            if !res.status().is_success() {
                let status = res.status();
                let text = res.text().await.unwrap_or_default();
                bail!("Ollama returned {status}: {text}");
            }
            let payload: Value = res.json().await.context("Invalid Ollama response JSON")?;
            payload["message"]["content"]
                .as_str()
                .ok_or_else(|| anyhow!("Missing message content in Ollama response"))?
                .to_string()
        }
    };

    parse_nutrition_json(&raw_text)
}

pub fn parse_nutrition_json(raw: &str) -> Result<NutritionEstimate> {
    let trimmed = raw.trim();
    let unfenced = if trimmed.starts_with("```") {
        let after_start = trimmed
            .split_once('\n')
            .map(|(_, rest)| rest)
            .unwrap_or(trimmed);
        after_start
            .rsplit_once("```")
            .map(|(body, _)| body.trim())
            .unwrap_or(after_start.trim())
    } else {
        trimmed
    };

    if let Ok(parsed) = serde_json::from_str::<NutritionEstimate>(unfenced) {
        return Ok(normalize_estimate(parsed));
    }

    let start = unfenced
        .find('{')
        .ok_or_else(|| anyhow!("No JSON object found in vision output"))?;
    let end = unfenced
        .rfind('}')
        .ok_or_else(|| anyhow!("Unterminated JSON object in vision output"))?;
    if end <= start {
        bail!("Invalid JSON object bounds in vision output");
    }
    let slice = &unfenced[start..=end];
    let parsed = serde_json::from_str::<NutritionEstimate>(slice)
        .context("Failed to parse nutrition JSON")?;
    Ok(normalize_estimate(parsed))
}

fn normalize_estimate(mut est: NutritionEstimate) -> NutritionEstimate {
    est.summary = est.summary.trim().to_string();
    if est.summary.is_empty() && !est.items.is_empty() {
        est.summary = est
            .items
            .iter()
            .map(|i| i.name.trim())
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }
    est.confidence = match est.confidence.trim().to_ascii_lowercase().as_str() {
        "low" => "low".into(),
        "high" => "high".into(),
        _ => "medium".into(),
    };
    est
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_raw_and_fenced_nutrition_json() -> Result<()> {
        let raw = r#"{"summary":"Oatmeal with berries","confidence":"high","calories_kcal":340,"protein_g":11.5,"carbs_g":56,"fat_g":7.2,"fiber_g":8.1,"items":[{"name":"Rolled oats","portion":"1 bowl","calories_kcal":280,"protein_g":10,"carbs_g":46,"fat_g":6,"fiber_g":6}]}"#;
        let parsed = parse_nutrition_json(raw)?;
        assert_eq!(parsed.summary, "Oatmeal with berries");
        assert_eq!(parsed.confidence, "high");
        assert_eq!(parsed.calories_kcal, 340.0);
        assert_eq!(parsed.items.len(), 1);

        let fenced = format!("Here is the analysis:\n```json\n{raw}\n```\n");
        let parsed2 = parse_nutrition_json(&fenced)?;
        assert_eq!(parsed, parsed2);
        Ok(())
    }

    #[test]
    fn rejects_non_json_output() {
        assert!(parse_nutrition_json("I cannot see any food.").is_err());
    }
}
