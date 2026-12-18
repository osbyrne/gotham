const $ = (id) => document.getElementById(id);
const say = (text) => ($("message").textContent = text);
const dialog = $("connection");
const tabs = document.querySelectorAll("nav button");
let kind = "Meal";
const localTime = (date = new Date()) =>
  new Date(date - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
$("start").value = localTime();
let automaticTime = true;
$("start").oninput = () => (automaticTime = false);
function refreshTime() {
  if (automaticTime && !$("end").value && document.activeElement !== $("start"))
    $("start").value = localTime();
}
window.addEventListener("pageshow", refreshTime);
document.addEventListener("visibilitychange", refreshTime);
setInterval(refreshTime, 30000);
if ("serviceWorker" in navigator)
  navigator.serviceWorker
    .register("/sw.js")
    .catch(() => say("Offline loading is unavailable."));
const db = new Promise((resolve, reject) => {
  const request = indexedDB.open("gotham-journal", 2);
  request.onupgradeneeded = (event) => {
    const entries =
      event.oldVersion === 0
        ? request.result.createObjectStore("entries", { keyPath: "id" })
        : request.transaction.objectStore("entries");
    entries.createIndex("timeline", ["start", "id"]);
  };
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});
async function store(method, value) {
  const database = await db;
  return new Promise((resolve, reject) => {
    const transaction = database.transaction(
      "entries",
      method.startsWith("get") ? "readonly" : "readwrite",
    );
    const table = transaction.objectStore("entries");
    const request =
      value === undefined ? table[method]() : table[method](value);
    transaction.oncomplete = () => resolve(request.result);
    transaction.onabort = () => reject(transaction.error);
  });
}
function update() {
  const meal = kind === "Meal";
  $("photo").hidden = !meal;
  $("finish").hidden = meal;
  $("end").disabled = meal;
  $("prompt").textContent = meal
    ? "What did you eat?"
    : kind === "Sleep"
      ? "Notes (optional)"
      : "What did you do?";
  $("note").required = kind !== "Sleep";
  $("when").textContent = meal ? "Eaten at" : "Started at";
  $("save").textContent =
    (meal || $("end").value ? "Save " : "Start ") + kind.toLowerCase();
}
const drafts = {};
for (const tab of tabs)
  tab.onclick = () => {
    drafts[kind] = {
      note: $("note").value,
      start: automaticTime ? null : $("start").value,
      end: $("end").value,
    };
    kind = tab.textContent;
    const draft = drafts[kind];
    $("note").value = draft?.note || "";
    automaticTime = !draft?.start;
    $("start").value = draft?.start || localTime();
    $("end").value = draft?.end || "";
    for (const button of tabs)
      button.setAttribute("aria-pressed", String(button === tab));
    say("");
    update();
  };
$("end").oninput = update;
$("take").onclick = () => $("camera").click();
$("pick").onclick = () => $("library").click();
for (const input of [$("camera"), $("library")])
  input.onchange = async () => {
    const file = input.files[0];
    if (!file) return;
    input.value = "";
    $("save").disabled = $("take").disabled = $("pick").disabled = true;
    try {
      const bitmap = await createImageBitmap(file);
      const canvas = document.createElement("canvas");
      const scale = Math.min(1, 1600 / Math.max(bitmap.width, bitmap.height));
      canvas.width = Math.max(1, Math.round(bitmap.width * scale));
      canvas.height = Math.max(1, Math.round(bitmap.height * scale));
      canvas
        .getContext("2d")
        .drawImage(bitmap, 0, 0, canvas.width, canvas.height);
      bitmap.close();
      $("preview").src = canvas.toDataURL("image/jpeg", 0.84);
      $("preview").hidden = false;
      say("");
    } catch {
      say("Could not read this photo. Try a JPEG or PNG.");
    } finally {
      $("save").disabled = $("take").disabled = $("pick").disabled = false;
    }
  };
$("entry").onsubmit = async (event) => {
  event.preventDefault();
  const note = $("note").value.trim();
  if (kind !== "Sleep" && !note) return say("Add a description.");
  if (kind === "Meal" && $("preview").hidden)
    return say("Take or choose a photo first.");
  const start = +new Date($("start").value);
  const end =
    kind !== "Meal" && $("end").value ? +new Date($("end").value) : null;
  if (start > Date.now() || end > Date.now() || (end !== null && end <= start))
    return say(
      "Check the times. The end must follow the start and neither can be in the future.",
    );
  if (kind === "Sleep" && end - start > 48 * 3600000)
    return say("Sleep sessions can last up to 48 hours.");
  $("save").disabled = true;
  try {
    await store("add", {
      id: crypto.randomUUID(),
      kind,
      note,
      start,
      end,
      photo: kind === "Meal" ? $("preview").src : null,
    });
    if (kind === "Meal") {
      $("preview").hidden = true;
      $("preview").removeAttribute("src");
    }
    $("note").value = $("end").value = "";
    automaticTime = true;
    $("start").value = localTime();
    update();
    say("Saved on this device.");
    navigator.storage?.persist?.().catch(() => {});
    await render();
  } catch {
    say("Could not save. Check the available storage.");
  } finally {
    $("save").disabled = false;
  }
};
function element(tag, text) {
  const node = document.createElement(tag);
  node.textContent = text;
  return node;
}
function action(label, run) {
  const button = element("button", label);
  button.onclick = async () => {
    button.disabled = true;
    try {
      await run();
      await render();
    } catch {
      say("Could not update this entry.");
    } finally {
      button.disabled = false;
    }
  };
  return button;
}
const stamp = (time) =>
  new Date(time).toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  });
let lastKey;
async function render(older = false) {
  const database = await db;
  const page = await new Promise((resolve, reject) => {
    const entries = [];
    const range = older ? IDBKeyRange.upperBound(lastKey, true) : null;
    const request = database
      .transaction("entries")
      .objectStore("entries")
      .index("timeline")
      .openCursor(range, "prev");
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const cursor = request.result;
      if (!cursor || entries.length === 20)
        return resolve({ entries, more: !!cursor });
      entries.push(cursor.value);
      cursor.continue();
    };
  });
  const { entries } = page;
  const last = entries.at(-1);
  lastKey = last && [last.start, last.id];
  $("older").hidden = !page.more;
  const list = $("history");
  if (!older) list.replaceChildren();
  if (!older && !entries.length) list.append(element("p", "No entries yet."));
  for (const item of entries) {
    const row = document.createElement("article");
    if (item.photo) {
      const image = new Image();
      image.src = item.photo;
      image.alt = item.note;
      image.loading = "lazy";
      const open = element("button", "");
      open.className = "thumbnail";
      open.append(image);
      open.onclick = () => {
        const full = $("viewer").querySelector("img");
        full.src = image.src;
        full.alt = image.alt;
        $("viewer").showModal();
      };
      row.append(open);
    }
    const detail = document.createElement("div");
    detail.append(
      element("strong", item.note || item.kind),
      element("br", ""),
      element(
        "small",
        item.kind +
          " · " +
          stamp(item.start) +
          (item.end ? " – " + stamp(item.end) : "") +
          (item.synced ? " · Sent" : ""),
      ),
    );
    row.append(detail);
    if (item.kind !== "Meal" && !item.end)
      row.append(
        action("Stop", async () => {
          item.end = Date.now();
          if (item.kind === "Sleep" && item.end - item.start > 48 * 3600000)
            return say(
              "This timer exceeds 48 hours. Log the correct times manually.",
            );
          await store("put", item);
        }),
      );
    row.append(
      action("Delete", async () => {
        if (
          confirm(
            "Delete this entry from this device? Any copy sent to Gotham will remain.",
          )
        )
          await store("delete", item.id);
      }),
    );
    list.append(row);
  }
}
$("connect").onclick = () => dialog.showModal();
$("cancel").onclick = () => dialog.close();
dialog.onclose = () => {
  $("key").value = "";
};
function timestamp(ms) {
  const date = new Date(ms);
  const offset = -date.getTimezoneOffset();
  const pad = (n) => String(n).padStart(2, "0");
  return (
    localTime(date) +
    ":" +
    pad(date.getSeconds()) +
    (offset < 0 ? "-" : "+") +
    pad(Math.floor(Math.abs(offset) / 60)) +
    ":" +
    pad(Math.abs(offset) % 60)
  );
}
$("sync").onsubmit = async (event) => {
  event.preventDefault();
  const key = $("key").value.trim();
  dialog.close();
  $("connect").disabled = true;
  $("history").inert = true;
  let count = 0;
  try {
    for (const id of await store("getAllKeys")) {
      const item = await store("get", id);
      if (!item) continue;
      if (
        item.synced ||
        item.kind === "Activity" ||
        (item.kind === "Sleep" && !item.end)
      )
        continue;
      const meal = item.kind === "Meal";
      const body = meal
        ? {
            eaten_at: timestamp(item.start),
            note: item.note,
            mime_type: "image/jpeg",
            image_base64: item.photo.split(",")[1],
          }
        : {
            started_at: timestamp(item.start),
            ended_at: timestamp(item.end),
            duration_minutes: Math.round((item.end - item.start) / 60000),
            mode: "manual",
            notes: item.note,
          };
      const response = await fetch(meal ? "/mobile/meals" : "/mobile/sleep", {
        method: "POST",
        headers: {
          Authorization: "Bearer " + key,
          "Content-Type": "application/json",
        },
        body: JSON.stringify({ ...body, external_id: item.id }),
      });
      if (!response.ok) throw Error(String(response.status));
      await response.json();
      await store("put", { ...item, synced: true });
      count++;
    }
    say(count ? "Sent to Gotham: " + count + "." : "Nothing new to send.");
  } catch (error) {
    say(
      error.message === "401"
        ? "Check your mobile key."
        : "Sync stopped. Check Gotham and retry. Entries are saved locally.",
    );
  } finally {
    $("connect").disabled = false;
    $("history").inert = false;
    await render();
  }
};
render().catch(() => {
  say("Device storage is unavailable.");
  $("save").disabled = true;
});
$("older").onclick = async () => {
  $("older").disabled = true;
  try {
    await render(true);
  } finally {
    $("older").disabled = false;
  }
};
$("viewer").querySelector("button").onclick = () => $("viewer").close();
$("viewer").onclose = () =>
  $("viewer").querySelector("img").removeAttribute("src");
window.addEventListener("beforeinstallprompt", (event) => {
  event.preventDefault();
  $("install").hidden = false;
  $("install").onclick = async () => {
    $("install").hidden = true;
    await event.prompt();
  };
});
$("backup").onclick = async () => {
  try {
    const entries = await store("getAll");
    const link = document.createElement("a");
    link.href = URL.createObjectURL(
      new Blob([JSON.stringify({ format: "gotham-1", entries })], {
        type: "application/json",
      }),
    );
    link.download = "gotham-" + localTime().slice(0, 10) + ".json";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  } catch {
    say("Could not create the backup.");
  }
};
$("restore").onclick = () => $("archive").click();
function validEntry(item) {
  const time = (value) =>
    Number.isSafeInteger(value) && Math.abs(value) < 8640000000000000;
  return (
    item &&
    typeof item.id === "string" &&
    /^[a-f0-9-]{36}$/i.test(item.id) &&
    ["Meal", "Sleep", "Activity"].includes(item.kind) &&
    typeof item.note === "string" &&
    item.note.length <= 500 &&
    time(item.start) &&
    (item.end === null || (time(item.end) && item.end >= item.start)) &&
    (item.kind === "Meal"
      ? typeof item.photo === "string" &&
        /^data:image\/jpeg;base64,[A-Za-z0-9+/]+=*$/.test(item.photo)
      : item.photo === null)
  );
}
$("archive").onchange = async (event) => {
  const file = event.target.files[0];
  if (!file) return;
  event.target.value = "";
  try {
    const backup = JSON.parse(await file.text());
    if (
      backup.format !== "gotham-1" ||
      !Array.isArray(backup.entries) ||
      !backup.entries.every(validEntry)
    )
      throw Error();
    const database = await db;
    let added = 0;
    await new Promise((resolve, reject) => {
      const tx = database.transaction("entries", "readwrite");
      const table = tx.objectStore("entries");
      tx.oncomplete = resolve;
      tx.onabort = reject;
      const keys = table.getAllKeys();
      keys.onsuccess = () => {
        const seen = new Set(keys.result);
        for (const entry of backup.entries) {
          if (seen.has(entry.id)) continue;
          seen.add(entry.id);
          table.add(entry);
          added++;
        }
      };
    });
    await render();
    say("Entries restored: " + added + ".");
  } catch {
    say("Restore failed. Check the backup file and available storage.");
  }
};
