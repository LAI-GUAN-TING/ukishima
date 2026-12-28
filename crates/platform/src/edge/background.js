// Ukishima asks for a playlist, and the window of YouTube Music that is there already goes to it. No other site can be
// seen from here, nothing is read out of the page but whether it plays, and nothing is sent anywhere but to Ukishima.
const HOST = "com.ukishima.music";
const SITE = "https://music.youtube.com/*";
const ID = /^[A-Za-z0-9_-]{2,64}$/;

let port = null;
let tries = 0;
let latest = 0;

function connect() {
  if (port) return;
  const p = chrome.runtime.connectNative(HOST);
  port = p;
  const since = Date.now();
  p.onMessage.addListener((m) => hear(p, m));
  p.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    if (port === p) port = null;
    if (Date.now() - since > 10000) tries = 0;
    // Ukishima was closed or replaced. Soon again at first, then now and then.
    if (tries < 5) setTimeout(connect, 1000 * 2 ** tries++);
  });
}
// A worker without anything to do is put to sleep; this wakes it up.
chrome.alarms.get("connect").then((a) => a || chrome.alarms.create("connect", { periodInMinutes: 1 }));
chrome.alarms.onAlarm.addListener(connect);
chrome.runtime.onStartup.addListener(connect);
chrome.runtime.onInstalled.addListener(connect);
connect();

async function hear(p, m) {
  if (!m || m.do !== "play" || !Number.isInteger(m.n)) return;
  const video = ID.test(m.video) ? m.video : "";
  const list = ID.test(m.list) ? m.list : "";
  const say = (is) => {
    try {
      p.postMessage({ n: m.n, is });
    } catch {
      // Nobody is listening any more.
    }
  };
  if (!video && !list) return say("failed");
  latest = m.n;
  try {
    say(await play(video, list, () => latest === m.n, say));
  } catch {
    say("failed");
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/// The page to use: a window of its own before a tab among others, and the one that plays before one that does not.
async function page() {
  const tabs = await chrome.tabs.query({ url: SITE });
  const rated = await Promise.all(
    tabs.map(async (t) => {
      const w = await chrome.windows.get(t.windowId).catch(() => null);
      return { t, r: (w && w.type !== "normal" ? 2 : 0) + (t.audible ? 1 : 0) };
    })
  );
  return rated.sort((a, b) => b.r - a.r)[0]?.t;
}

async function run(id, func, args) {
  const r = await chrome.scripting.executeScript({ target: { tabId: id }, world: "MAIN", func, args });
  return r[0]?.result;
}

async function play(video, list, wanted, say) {
  const tab = await page();
  if (!tab) return "none";
  say("moving");
  const url = "https://music.youtube.com/watch?" + [video && "v=" + video, list && "list=" + list].filter(Boolean).join("&");
  if (tab.status === "complete" && !tab.discarded) {
    const before = await run(tab.id, go, [video, list]).catch(() => null);
    if (before && (await plays(tab.id, video, list, before, wanted, 3500))) return "playing";
    if (!wanted()) return "dropped";
    // It would ask whether to leave the page, in a window that nobody looks at.
    await run(tab.id, quiet, []).catch(() => null);
  }
  await chrome.tabs.update(tab.id, { url });
  await sleep(400);
  if (await plays(tab.id, video, list, { id: "", list: "", at: 0 }, wanted, 11000)) return "playing";
  return wanted() ? "failed" : "dropped";
}

async function plays(id, video, list, before, wanted, ms) {
  const since = Date.now();
  while (Date.now() - since < ms) {
    await sleep(150);
    if (!wanted()) return false;
    const s = await run(id, look, []).catch(() => null);
    if (!s || !s.on) continue;
    const other = s.id !== before.id;
    const again = s.at < before.at || s.at < (Date.now() - since) / 1000 + 1;
    if (video ? s.id === video && (other || again) : (s.list === list || other) && (other || again)) return true;
  }
  return false;
}

// What follows runs inside the page.

/// The way YouTube Music itself goes from one to the next, without loading the page anew.
function go(videoId, playlistId) {
  const player = document.getElementById("movie_player");
  const app = document.querySelector("ytmusic-app");
  if (!player || !player.getVideoData || !app) return null;
  const v = document.querySelector("video");
  const before = { id: player.getVideoData()?.video_id || "", list: player.getPlaylistId?.() || "", at: v ? v.currentTime : 0 };
  const endpoint = videoId ? { watchEndpoint: playlistId ? { videoId, playlistId } : { videoId } } : { watchPlaylistEndpoint: { playlistId } };
  document.dispatchEvent(new CustomEvent("yt-navigate", { detail: { endpoint } }));
  return before;
}

function look() {
  const player = document.getElementById("movie_player");
  const v = document.querySelector("video");
  if (!player || !player.getVideoData || !v) return null;
  return { id: player.getVideoData()?.video_id || "", list: player.getPlaylistId?.() || "", at: v.currentTime, on: !v.paused && v.readyState > 2 };
}

function quiet() {
  window.onbeforeunload = null;
  window.addEventListener("beforeunload", (e) => e.stopImmediatePropagation(), true);
}
