// The rose, to try. A demo drawn by this page: the tabs are pretend, and nothing on the
// visitor's computer changes. The ring keeps the app's own numbers and rules, from
// crates/openlogi-overlay/src/rose.rs, so what the hand learns here is what the app does.
//
// The eight glyphs are Lucide's (https://lucide.dev), the same ones the app ships. ISC License.
// Copyright (c) Lucide Contributors. Portions copyright (c) Cole Bemis 2013-2022 (Feather, MIT).
(function () {
  "use strict";
  var pad = document.getElementById("pad"), box = document.getElementById("try");
  if (!pad || !box || !document.createElementNS) return;
  var NS = "http://www.w3.org/2000/svg";

  // Points, as in the app. A slot arms once the pointer is LEAN out and lets go LET_GO inside
  // that; past BREAK the line breaks, and it mends MEND back inside.
  var DISC = 76, LEAN = 16, LET_GO = 3, BREAK = 340, MEND = 12;
  var GLYPH_RADIUS = 47, GLYPH = 20, CROSS = 8;
  var READOUT_W = 160, READOUT_H = 25, READOUT_TOP = 90, EDGE_MARGIN = 8;
  var HOLD_SHOWS = 180;   // ms before a held ring draws as held
  var HOLD_OPENS = 240;   // ms a plain press must rest before it opens the ring (touch, trackpad)
  var STILL = 6;          // a right press that moves further than this is an ordinary right drag

  // Clockwise from east, the way the sector rule counts with screen Y pointing down.
  var SLOTS = [
    { code: "E", name: "Next Tab", run: "next", icon: '<path d="m9 18 6-6-6-6"/>' },
    { code: "SE", name: "Browser Forward", run: "forward", icon: '<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>' },
    { code: "S", name: "Reopen Tab", run: "reopen", icon: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>' },
    { code: "SW", name: "Close Tab", run: "close", icon: '<rect width="18" height="18" x="3" y="3" rx="2" ry="2"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/>' },
    { code: "W", name: "Previous Tab", run: "prev", icon: '<path d="m15 18-6-6 6-6"/>' },
    { code: "NW", name: "Browser Back", run: "back", icon: '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>' },
    { code: "N", name: "Reload Page", run: "reload", icon: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>' },
    { code: "NE", name: "New Tab", run: "new", icon: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M8 12h8"/><path d="M12 8v8"/>' }
  ];

  // The slot whose 45 degree sector holds the direction; a boundary rounds away from east.
  function sector(dx, dy) {
    var eighths = Math.atan2(dy, dx) / (Math.PI / 4);
    var index = (eighths < 0 ? -1 : 1) * Math.round(Math.abs(eighths));
    return ((index % 8) + 8) % 8;
  }

  // Which slot the line arms as the pointer moves.
  function Arming() { this.armed = null; this.broken = false; }
  Arming.prototype.follow = function (dx, dy) {
    var distance = Math.sqrt(dx * dx + dy * dy);
    this.broken = this.broken ? distance >= BREAK - MEND : distance > BREAK;
    var reach = this.armed === null ? LEAN : LEAN - LET_GO;
    this.armed = !this.broken && distance >= reach ? sector(dx, dy) : null;
  };

  // The pretend browser the ring drives.
  var MAX_TABS = 6, PAGES = 3;
  var browser = { tabs: [{ id: 1, page: 2 }, { id: 2, page: 2 }, { id: 3, page: 2 }], active: 1, closed: [], next: 4 };
  var cells = [].slice.call(document.querySelectorAll("#tabs span"));
  var where = document.getElementById("where"), ran = document.getElementById("ran");
  function two(n) { return (n < 10 ? "0" : "") + n; }
  function paintBrowser() {
    cells.forEach(function (cell, i) {
      var tab = browser.tabs[i];
      cell.textContent = tab ? two(tab.id) : "\u2014";
      cell.className = tab ? (i === browser.active ? "on" : "") : "none";
    });
    var tab = browser.tabs[browser.active];
    where.textContent = "Tab " + two(tab.id) + " \u00b7 page " + tab.page + " of " + PAGES;
  }
  var ACTS = {
    next: function () { browser.active = (browser.active + 1) % browser.tabs.length; },
    prev: function () { browser.active = (browser.active + browser.tabs.length - 1) % browser.tabs.length; },
    forward: function () { var t = browser.tabs[browser.active]; if (t.page >= PAGES) return "no page ahead"; t.page += 1; },
    back: function () { var t = browser.tabs[browser.active]; if (t.page <= 1) return "no page behind"; t.page -= 1; },
    reload: function () {},
    "new": function () {
      if (browser.tabs.length >= MAX_TABS) return "six tabs is the limit here";
      browser.tabs.push({ id: browser.next++, page: 1 }); browser.active = browser.tabs.length - 1;
    },
    close: function () {
      if (browser.tabs.length <= 1) return "the last tab stays";
      browser.closed.push(browser.tabs.splice(browser.active, 1)[0]);
      browser.active = Math.min(browser.active, browser.tabs.length - 1);
    },
    reopen: function () {
      if (!browser.closed.length) return "nothing closed yet";
      if (browser.tabs.length >= MAX_TABS) return "six tabs is the limit here";
      browser.tabs.push(browser.closed.pop()); browser.active = browser.tabs.length - 1;
    }
  };

  // The side panel: the mouse, the four steps, and what ran.
  var steps = [].slice.call(document.querySelectorAll("#steps li"));
  var keyL = document.getElementById("key-l"), keyR = document.getElementById("key-r");
  var settle = null;
  function step(n) { steps.forEach(function (li, i) { li.className = i + 1 === n ? "on" : ""; }); }
  function keys(left, right) {
    if (keyL) keyL.setAttribute("class", left ? "held" : "");
    if (keyR) keyR.setAttribute("class", right ? "held" : "");
  }
  function say(text, live) { ran.textContent = text; ran.className = live ? "live" : ""; }

  // The ring itself, in a layer over the whole window that takes no clicks.
  var layer, svg, ring, top, wedges = [], glyphs = [], hub, cross, line, readout, square, label, code;
  function el(name, attrs, parent) {
    var node = document.createElementNS(NS, name);
    for (var k in attrs) node.setAttribute(k, attrs[k]);
    if (parent) parent.appendChild(node);
    return node;
  }
  function polar(radius, angle) { return (radius * Math.cos(angle)).toFixed(3) + " " + (radius * Math.sin(angle)).toFixed(3); }
  function build() {
    layer = document.createElement("div");
    layer.className = "rose-layer";
    layer.setAttribute("aria-hidden", "true");
    svg = el("svg", { width: "100%", height: "100%" }, layer);
    ring = el("g", {}, svg);
    el("circle", { r: DISC, "class": "rose-disc" }, ring);
    var seams = "";
    SLOTS.forEach(function (slot, i) {
      var a0 = (i - 0.5) * Math.PI / 4, a1 = (i + 0.5) * Math.PI / 4;
      wedges.push(el("path", {
        d: "M" + polar(LEAN, a0) + "L" + polar(DISC, a0) + "A" + DISC + " " + DISC + " 0 0 1 " + polar(DISC, a1) +
           "L" + polar(LEAN, a1) + "A" + LEAN + " " + LEAN + " 0 0 0 " + polar(LEAN, a0) + "Z"
      }, ring));
      seams += "M" + polar(LEAN, a0) + "L" + polar(DISC, a0);
    });
    el("path", { d: seams, "class": "rose-edge" }, ring);
    el("circle", { r: DISC, "class": "rose-edge" }, ring);
    hub = el("circle", { r: LEAN }, ring);
    line = el("line", { "class": "rose-line" }, svg);
    top = el("g", {}, svg);
    var half = CROSS / 2;
    cross = el("path", { d: "M" + -half + " " + -half + "L" + half + " " + half + "M" + half + " " + -half + "L" + -half + " " + half, "class": "rose-cross" }, top);
    SLOTS.forEach(function (slot, i) {
      var a = i * Math.PI / 4, x = GLYPH_RADIUS * Math.cos(a) - GLYPH / 2, y = GLYPH_RADIUS * Math.sin(a) - GLYPH / 2;
      var g = el("g", { transform: "translate(" + x.toFixed(2) + " " + y.toFixed(2) + ") scale(" + GLYPH / 24 + ")", "class": "rose-glyph" }, top);
      g.innerHTML = slot.icon;
      glyphs.push(g);
    });
    readout = document.createElement("div");
    readout.className = "rose-readout";
    square = document.createElement("i"); label = document.createElement("span"); code = document.createElement("b");
    readout.appendChild(square); readout.appendChild(label); readout.appendChild(code);
    layer.appendChild(readout);
    document.body.appendChild(layer);
  }

  // One session: from the press that opens the ring to the release that ends it.
  var s = null;
  function fit(at, low, high, size) {
    var min = EDGE_MARGIN - low, max = size - EDGE_MARGIN - high;
    return min > max ? size / 2 : Math.min(Math.max(at, min), max);
  }
  function open(x, y, by) {
    if (!layer) build();
    clearTimeout(settle);
    var above = by === "touch";   // a finger covers what is under it, so the readout goes above
    var low = above ? -(READOUT_TOP + READOUT_H) : -DISC, high = above ? DISC : READOUT_TOP + READOUT_H;
    s = {
      by: by, press: [x, y], at: [x, y], arming: new Arming(), held: false, moved: false, above: above,
      centre: [fit(x, -READOUT_W / 2, READOUT_W / 2, window.innerWidth), fit(y, low, high, window.innerHeight)]
    };
    s.timer = setTimeout(function () { if (s) { s.held = true; draw(); } }, HOLD_SHOWS);
    ring.setAttribute("transform", "translate(" + s.centre[0] + " " + s.centre[1] + ")");
    top.setAttribute("transform", "translate(" + s.centre[0] + " " + s.centre[1] + ")");
    readout.style.left = (s.centre[0] - READOUT_W / 2) + "px";
    readout.style.top = (s.centre[1] + (above ? -(READOUT_TOP + READOUT_H) : READOUT_TOP)) + "px";
    layer.className = "rose-layer on";
    box.classList.add("open");
    say("", false);
    draw();
  }
  function move(x, y) {
    if (!s) return;
    s.at = [x, y];
    s.arming.follow(x - s.press[0], y - s.press[1]);
    if (!s.moved && s.arming.armed !== null) { s.moved = true; step(3); }
    draw();
  }
  function draw() {
    var armed = s.arming.armed, pressed = s.held ? armed : null, dismiss = armed === null;
    wedges.forEach(function (w, i) { w.setAttribute("class", i === pressed ? "rose-wedge pressed" : "rose-wedge"); });
    glyphs.forEach(function (g, i) { g.setAttribute("class", i === pressed ? "rose-glyph pressed" : "rose-glyph"); });
    hub.setAttribute("class", dismiss && s.held ? "rose-hub pressed" : armed !== null ? "rose-hub armed" : "rose-hub");
    cross.setAttribute("class", dismiss && s.held ? "rose-cross pressed" : "rose-cross");
    line.setAttribute("x1", s.press[0]); line.setAttribute("y1", s.press[1]);
    line.setAttribute("x2", s.at[0]); line.setAttribute("y2", s.at[1]);
    line.setAttribute("class", s.arming.broken ? "rose-line broken" : armed !== null ? "rose-line armed" : "rose-line");
    readout.className = "rose-readout" + (s.held ? " held" : "");
    square.className = armed !== null ? "live" : "";
    label.textContent = armed !== null ? SLOTS[armed].name : "Dismiss";
    code.textContent = armed !== null ? SLOTS[armed].code : "";
  }
  function close(run) {
    if (!s) return;
    clearTimeout(s.timer);
    var armed = run ? s.arming.armed : null;
    s = null;
    layer.className = "rose-layer";
    box.classList.remove("open");
    keys(false, false);
    if (armed === null) {
      step(0); say(run ? "Dismissed: nothing ran" : "", false);
    } else {
      var slot = SLOTS[armed], refused = ACTS[slot.run]();
      paintBrowser();
      step(4); say(slot.name + " runs" + (refused ? ": " + refused : ""), true);
    }
    settle = setTimeout(function () { step(0); ran.className = ""; }, 1400);
  }

  // A mouse: hold right, add left. The left button may go; letting go of the right ends it.
  var right = false, from = null, guard = 0;
  function onMove(e) {
    // A button let go where no release reached this page (outside the window, say) ends it quietly.
    var want = s ? (s.by === "rocker" ? 2 : 1) : right ? 2 : 0;
    if (want && typeof e.buttons === "number" && !(e.buttons & want)) { onLost(); return; }
    if (right && !s && from) {
      var dx = e.clientX - from[0], dy = e.clientY - from[1];
      if (dx * dx + dy * dy > STILL * STILL) {   // as in the app: no rocker starts from a moving press
        right = false; keys(false, false); step(0); say("Moved first: an ordinary right drag", false);
      }
      return;
    }
    move(e.clientX, e.clientY);
  }
  function onUp(e) {
    if (e.button === 2) {
      right = false;
      guard = Date.now() + 500;   // where the menu comes on release, keep it away from this one
      if (s && s.by === "rocker") close(true); else { keys(false, false); step(0); }
      unwatch();
    } else if (e.button === 0) {
      if (s && s.by === "rocker") keys(false, true);
      else if (s && s.by === "hold") { close(true); unwatch(); }
      else { clearTimeout(resting); if (!right && !(e.buttons & 2)) unwatch(); }
    }
  }
  function onMenu(e) { if (s || right || Date.now() < guard) e.preventDefault(); }
  function onLost() { right = false; clearTimeout(resting); close(false); keys(false, false); step(0); unwatch(); }
  var watching = false;
  function watch() {
    if (watching) return; watching = true;
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("contextmenu", onMenu);
    window.addEventListener("blur", onLost);
  }
  function unwatch() {
    if (!watching || s || right) return; watching = false;
    window.removeEventListener("mousemove", onMove);
    window.removeEventListener("mouseup", onUp);
    window.removeEventListener("blur", onLost);
    setTimeout(function () { if (!watching) window.removeEventListener("contextmenu", onMenu); }, 600);
  }
  var resting = null, touching = false;
  pad.addEventListener("contextmenu", function (e) { e.preventDefault(); });
  pad.addEventListener("mousedown", function (e) {
    if (touching || s) return;
    if (right && typeof e.buttons === "number" && !(e.buttons & 2)) right = false;
    if (e.button === 2) {
      right = true; from = [e.clientX, e.clientY]; keys(false, true); step(1); say("", false); watch();
    } else if (e.button === 0 && right) {
      e.preventDefault();
      keys(true, true); step(2); open(e.clientX, e.clientY, "rocker");
    } else if (e.button === 0 && !(e.buttons & 2)) {
      // No second button to hand: a press that rests opens the ring too.
      e.preventDefault();
      var x = e.clientX, y = e.clientY;
      watch();
      resting = setTimeout(function () { keys(true, false); step(2); open(x, y, "hold"); }, HOLD_OPENS);
    }
  });

  // A finger: press and hold, move, lift. A swipe that starts here still scrolls the page.
  var finger = null;
  function touchAt(e) {
    for (var i = 0; i < e.changedTouches.length; i++) if (e.changedTouches[i].identifier === finger.id) return e.changedTouches[i];
    return null;
  }
  pad.addEventListener("touchstart", function (e) {
    if (s || e.touches.length !== 1) return;
    var t = e.changedTouches[0];
    touching = true;
    finger = { id: t.identifier, x: t.clientX, y: t.clientY };
    step(1);
    finger.timer = setTimeout(function () { if (finger) { step(2); open(finger.x, finger.y, "touch"); } }, HOLD_OPENS);
  }, { passive: true });
  pad.addEventListener("touchmove", function (e) {
    if (!finger) return;
    var t = touchAt(e);
    if (!t) return;
    if (s) { e.preventDefault(); move(t.clientX, t.clientY); return; }
    var dx = t.clientX - finger.x, dy = t.clientY - finger.y;
    if (dx * dx + dy * dy > 64) { clearTimeout(finger.timer); finger = null; step(0); }   // a swipe: let the page scroll
  }, { passive: false });
  function touchEnd(run) {
    return function (e) {
      if (!finger || !touchAt(e)) return;
      clearTimeout(finger.timer); finger = null;
      if (s) { if (run) e.preventDefault(); close(run); } else step(0);
      setTimeout(function () { touching = false; }, 700);   // the mouse events a tap leaves behind
    };
  }
  pad.addEventListener("touchend", touchEnd(true));
  pad.addEventListener("touchcancel", touchEnd(false));
  document.addEventListener("visibilitychange", function () { if (document.hidden && (s || right)) onLost(); });

  // A device with no mouse gets the words for a finger.
  if (window.matchMedia && matchMedia("(hover: none) and (pointer: coarse)").matches) box.classList.add("touch");
  paintBrowser();
  document.documentElement.className += " rose-ready";
})();
