import init, { evaluate_command } from "./pkg/accessible_scorebook.js";

const KEY = "accessible-scorebook-history";
const $ = (id) => document.getElementById(id);
let history = [];
try { history = JSON.parse(localStorage.getItem(KEY) || "[]"); } catch { history = []; }

function save() {
  try { localStorage.setItem(KEY, JSON.stringify(history)); } catch { /* private mode */ }
}

function render(r, say) {
  $("say").textContent = "";
  // Clearing first makes screen readers announce repeated sentences too.
  setTimeout(() => { $("say").textContent = say; }, 50);
  $("status").textContent = r.status;
  $("card").innerHTML = r.html;
  lastText = r.text;
}

let lastText = "";

function run(line) {
  return JSON.parse(evaluate_command(history.join("\n"), line));
}

function enter(line) {
  const t = line.trim();
  if (!t) return;
  if (t.toLowerCase() === "undo") { undo(); return; }
  const r = run(t);
  if (r.kind === "change") { history.push(t); save(); }
  render(r, r.say);
}

function undo() {
  if (history.length === 0) { render(run(""), "Nothing to undo."); return; }
  const removed = history.pop();
  save();
  const r = run("");
  render(r, `Removed ${removed}. ${r.say}`);
}

await init();
const start = run("");
render(start, history.length ? `Game restored. ${start.say}` : "New game. Type help for the notations.");

$("entry").addEventListener("submit", (e) => {
  e.preventDefault();
  enter($("cmd").value);
  $("cmd").value = "";
  $("cmd").focus();
});
$("undo").addEventListener("click", undo);
$("newgame").addEventListener("click", () => {
  if (history.length && !confirm("Start a new game? The current scorecard will be erased.")) return;
  history = [];
  save();
  render(run(""), "New game started.");
  $("cmd").focus();
});
$("save").addEventListener("click", () => {
  const blob = new Blob([lastText], { type: "text/plain" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = `scorecard-${new Date().toISOString().slice(0, 10)}.txt`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  $("say").textContent = "Scorecard saved as a text file.";
});
