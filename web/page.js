// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

// The page: a board, and what Calvin has to say. It knows no chess; every
// legal move and every result comes from Calvin.

const element = (id) => document.getElementById(id);
const PIECES = { p: "pawn", n: "knight", b: "bishop", r: "rook", q: "queen", k: "king" };
const FILES = "abcdefgh";

const state = {
  mode: "play",
  /** The colour the visitor plays: "w" or "b". */
  visitor: "w",
  turned: false,
  paused: false,
  /** The moves so far, such as "e2e4". */
  moves: [],
  /** What Calvin said about the position; null until it has. */
  facts: null,
  /** The square of the piece picked up to move. */
  chosen: null,
  /** Whether Calvin is choosing a move. */
  thinking: false,
};

// ---- Talking to Calvin ----

let module;
let worker;
let busy = false;

/** Sends a request. One that is still being answered is given up. */
function ask(request, hear) {
  if (busy || !worker) {
    worker?.terminate();
    worker = new Worker("worker.js", { type: "module" });
    worker.postMessage({ module });
  }
  busy = true;
  worker.onmessage = ({ data }) => {
    if (data.done) {
      busy = false;
      hear("done", "");
      return;
    }
    const space = data.line.indexOf(" ");
    if (space < 0) hear(data.line, "");
    else hear(data.line.slice(0, space), data.line.slice(space + 1));
  };
  worker.onerror = (event) => {
    fail(event.message);
  };
  worker.postMessage({ request });
}

function fail(reason) {
  console.error(reason);
  worker?.terminate();
  worker = undefined;
  busy = false;
  state.thinking = false;
  element("status").textContent = "Something went wrong. Reload the page to start again.";
}

/** Whether Calvin is the one to move after this many moves. */
function calvinMoves() {
  if (state.mode === "watch") return !state.paused;
  return (state.moves.length % 2 === 0 ? "w" : "b") !== state.visitor;
}

/** Asks about the position, and for a move if it is Calvin's turn. */
function proceed() {
  const thinks = calvinMoves();
  let request = `moves ${state.moves.join(" ")}\n`;
  if (thinks) {
    request += `think ${element("time").value}\nvariety ${Math.floor(Math.random() * 1000)}\n`;
  }
  const facts = { legal: [], played: [] };
  let answer = null;
  state.thinking = thinks;
  state.chosen = null;
  ask(request, (word, rest) => {
    switch (word) {
      case "legal":
        facts.legal = rest ? rest.split(" ") : [];
        break;
      case "played":
        facts.played = rest ? rest.split(" ") : [];
        break;
      case "position":
      case "check":
      case "result":
        facts[word] = rest;
        break;
      case "version":
        element("version").textContent = rest;
        break;
      case "thought":
        if (state.facts !== facts) accept(facts);
        showThought(rest);
        break;
      case "move":
        answer = rest;
        break;
      case "error":
        fail(rest);
        break;
      case "done":
        state.thinking = false;
        if (state.facts !== facts) accept(facts);
        if (answer) {
          state.moves.push(answer);
          proceed();
        }
        break;
    }
  });
}

function accept(facts) {
  state.facts = facts;
  show();
}

function restart() {
  state.moves = [];
  state.paused = false;
  clearThought();
  proceed();
}

// ---- Showing things ----

const squares = new Map();

function buildBoard() {
  const board = element("board");
  board.replaceChildren();
  squares.clear();
  for (let row = 0; row < 8; row += 1) {
    for (let column = 0; column < 8; column += 1) {
      const file = state.turned ? 7 - column : column;
      const rank = state.turned ? row + 1 : 8 - row;
      const name = FILES[file] + rank;
      const square = document.createElement("button");
      square.type = "button";
      square.className = "square";
      square.dataset.square = name;
      square.classList.toggle("dark", (file + rank) % 2 === 1);
      if (column === 0) square.append(label("rank", rank));
      if (row === 7) square.append(label("file", FILES[file]));
      board.append(square);
      squares.set(name, square);
    }
  }
  document.querySelector(".bar").classList.toggle("turned", state.turned);
}

function label(kind, text) {
  const span = document.createElement("span");
  span.className = kind;
  span.textContent = text;
  span.setAttribute("aria-hidden", "true");
  return span;
}

/** The pieces of a position in FEN, by square: "P" is a white pawn. */
function pieces(position) {
  const found = new Map();
  position.split(" ")[0].split("/").forEach((row, index) => {
    let file = 0;
    for (const letter of row) {
      if (letter >= "1" && letter <= "8") file += Number(letter);
      else {
        found.set(FILES[file] + (8 - index), letter);
        file += 1;
      }
    }
  });
  return found;
}

const colourOf = (letter) => (letter === letter.toUpperCase() ? "w" : "b");
const picture = (letter) => `pieces/${colourOf(letter)}${letter.toLowerCase()}.svg`;
const nameOf = (letter) =>
  `${colourOf(letter) === "w" ? "white" : "black"} ${PIECES[letter.toLowerCase()]}`;

function show() {
  const { facts, moves } = state;
  const standing = pieces(facts.position);
  const last = moves.at(-1) ?? "";
  for (const [name, square] of squares) {
    const letter = standing.get(name);
    let image = square.querySelector("img");
    if (!letter) image?.remove();
    else {
      if (!image) {
        image = document.createElement("img");
        image.alt = "";
        image.draggable = false;
        // A picture lost on the way is asked for once more.
        image.onerror = () => {
          image.onerror = null;
          setTimeout(() => (image.src = `${image.getAttribute("src")}?again`), 1000);
        };
        square.prepend(image);
      }
      if (!image.getAttribute("src")?.startsWith(picture(letter))) image.src = picture(letter);
    }
    square.setAttribute("aria-label", letter ? `${name}, ${nameOf(letter)}` : name);
    square.classList.toggle("last", name === last.slice(0, 2) || name === last.slice(2, 4));
    square.classList.toggle("check", name === facts.check);
  }
  showChoice();
  showStatus();
  showMoves();
  element("undo").disabled = ownMoves() === 0;
}

/** Marks the piece picked up, and where it may go. */
function showChoice() {
  const targets = new Set(targetsFrom(state.chosen).map((move) => move.slice(2, 4)));
  for (const [name, square] of squares) {
    square.classList.toggle("chosen", name === state.chosen);
    square.classList.toggle("target", targets.has(name));
  }
}

function showStatus() {
  const { facts, mode, visitor, thinking, paused } = state;
  let text;
  if (facts.result) {
    const [score, ...reason] = facts.result.split(" ");
    const winner = { "1-0": "w", "0-1": "b" }[score];
    const why = reason.join(" ");
    if (!winner) text = `Draw: ${why}`;
    else if (mode === "watch") text = `${winner === "w" ? "White" : "Black"} wins by ${why}`;
    else text = winner === visitor ? `You win by ${why}!` : `Calvin wins by ${why}`;
  } else if (mode === "watch") {
    const side = facts.position.split(" ")[1] === "w" ? "White" : "Black";
    text = paused ? "Paused" : `${side} is thinking…`;
  } else if (thinking) text = "Calvin is thinking…";
  else text = facts.check ? "Your move: you are in check" : "Your move";
  element("status").textContent = text;
}

function showMoves() {
  const list = element("moves");
  const { played } = state.facts;
  const rows = [];
  for (let index = 0; index < played.length; index += 2) {
    const row = document.createElement("li");
    for (const text of played.slice(index, index + 2)) {
      const move = document.createElement("span");
      move.textContent = text;
      row.append(move);
    }
    rows.push(row);
  }
  list.replaceChildren(...rows);
  list.scrollTop = list.scrollHeight;
}

function showThought(text) {
  const [depth, score, positions, time, ...line] = text.split(" ");
  const speed = Number(time) > 0 ? Number(positions) / Number(time) : 0;
  element("score").textContent = score;
  element("effort").textContent =
    `depth ${depth}, ${Number(positions).toLocaleString("en")} positions` +
    (speed ? `, ${(speed / 1000).toFixed(1)} million a second` : "");
  element("line").textContent = line.join(" ");
  element("white-share").style.height = `${share(score)}%`;
}

/** How much of the bar is White's, in percent. */
function share(score) {
  if (score.includes("#")) return score.startsWith("+") ? 100 : 0;
  return 100 / (1 + Math.exp(-0.5 * Number(score)));
}

function clearThought() {
  element("score").textContent = "–";
  element("effort").textContent = "";
  element("line").textContent = "";
  element("white-share").style.height = "50%";
}

// ---- The visitor's moves ----

const visitorMayMove = () =>
  state.mode === "play" && !state.thinking && !busy && state.facts && !state.facts.result;

function targetsFrom(square) {
  if (!square || !visitorMayMove()) return [];
  return state.facts.legal.filter((move) => move.startsWith(square));
}

function choose(square) {
  state.chosen = square;
  showChoice();
}

async function tryMove(from, to) {
  const found = targetsFrom(from).filter((move) => move.slice(2, 4) === to);
  if (found.length === 0) return false;
  choose(null);
  const move = found.length === 1 ? found[0] : await askPromotion(found);
  if (move && visitorMayMove()) {
    state.moves.push(move);
    proceed();
  }
  return true;
}

/** Lets the visitor pick what a pawn becomes. */
function askPromotion(moves) {
  const dialog = element("promotion");
  dialog.replaceChildren(
    ...["q", "r", "b", "n"].map((letter) => {
      const button = document.createElement("button");
      const image = document.createElement("img");
      image.src = `pieces/${state.visitor}${letter}.svg`;
      image.alt = PIECES[letter];
      button.append(image);
      button.onclick = () => dialog.close(moves.find((move) => move.endsWith(letter)));
      return button;
    }),
  );
  dialog.returnValue = "";
  dialog.showModal();
  return new Promise((resolve) => {
    dialog.onclose = () => resolve(dialog.returnValue);
  });
}

/** How many of the moves so far are the visitor's. */
function ownMoves() {
  const count = state.moves.length;
  return state.visitor === "w" ? Math.ceil(count / 2) : Math.floor(count / 2);
}

function takeBack() {
  if (ownMoves() === 0) return;
  // Back to where the visitor last had the move.
  do state.moves.pop();
  while (calvinMoves());
  proceed();
}

/** Clicking picks up and puts down; so does dragging. */
function listenToBoard() {
  const board = element("board");
  const squareAt = (event) =>
    document.elementFromPoint(event.clientX, event.clientY)?.closest?.(".square")?.dataset.square;
  let drag = null;

  const endDrag = () => {
    drag?.image?.remove();
    squares.get(drag?.from)?.classList.remove("lifted");
    drag = null;
  };

  board.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const from = squareAt(event);
    if (targetsFrom(from).length === 0) return;
    drag = { from, x: event.clientX, y: event.clientY, image: null, again: state.chosen === from };
    choose(from);
    board.setPointerCapture(event.pointerId);
  });

  board.addEventListener("pointermove", (event) => {
    if (!drag) return;
    if (!drag.image) {
      if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 5) return;
      const original = squares.get(drag.from).querySelector("img");
      drag.image = original.cloneNode();
      drag.image.className = "dragged";
      drag.image.style.width = `${original.clientWidth}px`;
      document.body.append(drag.image);
      squares.get(drag.from).classList.add("lifted");
    }
    drag.image.style.left = `${event.clientX}px`;
    drag.image.style.top = `${event.clientY}px`;
  });

  board.addEventListener("pointerup", (event) => {
    if (!drag) return;
    const { from, image, again } = drag;
    endDrag();
    const to = squareAt(event);
    if (image && to !== from) tryMove(from, to).then((moved) => moved || choose(null));
    else if (again) choose(null);
  });

  board.addEventListener("pointercancel", endDrag);

  // The second click of a move, and the keyboard.
  board.addEventListener("click", (event) => {
    const square = event.target.closest(".square")?.dataset.square;
    if (!square || !visitorMayMove()) return;
    if (state.chosen && state.chosen !== square) {
      tryMove(state.chosen, square).then((moved) => {
        if (!moved) choose(targetsFrom(square).length ? square : null);
      });
    } else if (event.detail === 0) {
      choose(state.chosen === square || !targetsFrom(square).length ? null : square);
    }
  });
}

// ---- The controls ----

function turnBoard(turned) {
  state.turned = turned;
  buildBoard();
  if (state.facts) show();
}

function enterMode() {
  state.mode = location.hash === "#watch" ? "watch" : "play";
  for (const link of document.querySelectorAll("nav a")) {
    const current = link.hash === `#${state.mode}`;
    if (current) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  }
  for (const control of document.querySelectorAll(".play-only")) {
    control.hidden = state.mode !== "play";
  }
  for (const control of document.querySelectorAll(".watch-only")) {
    control.hidden = state.mode !== "watch";
  }
  element("pause").textContent = "Pause";
  turnBoard(state.mode === "play" && state.visitor === "b");
  restart();
}

function listenToControls() {
  element("new").onclick = () => {
    element("pause").textContent = "Pause";
    restart();
  };
  element("undo").onclick = takeBack;
  element("flip").onclick = () => turnBoard(!state.turned);
  element("colour").onclick = () => {
    state.visitor = state.visitor === "w" ? "b" : "w";
    element("colour").textContent = state.visitor === "w" ? "Play Black" : "Play White";
    turnBoard(state.visitor === "b");
    restart();
  };
  element("pause").onclick = () => {
    state.paused = !state.paused;
    element("pause").textContent = state.paused ? "Go on" : "Pause";
    proceed();
  };
  window.addEventListener("hashchange", enterMode);
}

async function start() {
  buildBoard();
  try {
    const response = await fetch("calvin.wasm");
    if (!response.ok) throw new Error(`calvin.wasm: ${response.status}`);
    module = await WebAssembly.compile(await response.arrayBuffer());
  } catch (reason) {
    console.error(reason);
    element("status").textContent =
      "Calvin could not be loaded. It needs a recent browser: Chrome, Edge, Firefox, or Safari 16.4 or later.";
    return;
  }
  listenToBoard();
  listenToControls();
  enterMode();
}

start();
