const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const countEl = document.getElementById("count");
const footnoteEl = document.getElementById("footnote");
const progressEl = document.getElementById("progress");

function render(snapshot) {
  if (snapshot.phase !== "break") return;
  const { remaining, total, asleep } = snapshot;
  countEl.textContent = remaining;
  footnoteEl.textContent = asleep
    ? "paused while asleep"
    : `back in ${remaining} ${remaining === 1 ? "second" : "seconds"}`;
  progressEl.style.width = `${((total - remaining) / total) * 100}%`;
}

listen("tick", (event) => render(event.payload));
invoke("get_state").then(render);

// The overlay is deliberately inert: no context menu, no shortcuts,
// nothing to interact with until the 20 seconds are up.
document.addEventListener("contextmenu", (e) => e.preventDefault());
document.addEventListener("keydown", (e) => e.preventDefault());
