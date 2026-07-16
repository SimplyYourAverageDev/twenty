const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const timeEl = document.getElementById("time");
const phaseEl = document.getElementById("phase");
const stateEl = document.getElementById("state");
const breaksEl = document.getElementById("breaks");
const progressEl = document.getElementById("progress");
const pauseBtn = document.getElementById("pause");

function formatClock(totalSeconds) {
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

function render(snapshot) {
  const { phase, remaining, total, paused, asleep, breaks_completed } = snapshot;

  timeEl.textContent = formatClock(remaining);
  timeEl.classList.toggle("is-paused", paused || asleep);
  phaseEl.textContent = phase === "break" ? "on break — eyes away" : "next break in";

  const state = asleep ? "asleep" : paused ? "paused" : phase === "break" ? "break" : "running";
  stateEl.textContent = state;
  stateEl.classList.toggle("is-live", state === "running" || state === "break");

  breaksEl.textContent = `${breaks_completed} ${breaks_completed === 1 ? "break" : "breaks"}`;
  progressEl.style.width = `${((total - remaining) / total) * 100}%`;

  pauseBtn.innerHTML = paused
    ? '<span class="bracket">[</span> resume <span class="bracket">]</span>'
    : '<span class="bracket">[</span> pause <span class="bracket">]</span>';
  pauseBtn.disabled = phase === "break";
}

listen("tick", (event) => render(event.payload));
invoke("get_state").then(render);

pauseBtn.addEventListener("click", () => invoke("toggle_pause"));
document.getElementById("break-now").addEventListener("click", () => invoke("break_now"));
document.addEventListener("contextmenu", (e) => e.preventDefault());
