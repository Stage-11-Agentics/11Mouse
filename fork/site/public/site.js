(function () {
  "use strict";
  var root = document.documentElement;
  var mq = function (q) { return window.matchMedia ? matchMedia(q) : { matches: false, addEventListener: function () {} }; };
  var dark = mq("(prefers-color-scheme: dark)"), phone = mq("(max-width: 640px)"), calm = mq("(prefers-reduced-motion: reduce)");
  var listen = function (m, fn) { if (m.addEventListener) m.addEventListener("change", fn); else if (m.addListener) m.addListener(fn); };
  function theme() { return root.getAttribute("data-theme") === "dark" ? "dark" : "light"; }
  function saved() { try { var t = localStorage.getItem("theme"); return t === "light" || t === "dark" ? t : null; } catch (e) { return null; } }

  // The film: one cut per theme, and a near-square cut for phones. The page's markup already
  // names all four with media queries; this only steps in when the theme was chosen by hand.
  var film = document.getElementById("film"), toggle = document.getElementById("film-toggle");
  var stopped = calm.matches;
  function label() {
    if (!toggle) return;
    toggle.textContent = stopped ? "Play" : "Pause";
    toggle.setAttribute("aria-label", stopped ? "Play the film" : "Pause the film");
  }
  function play() {
    if (stopped || !film) return;
    var p = film.play();
    if (p && p.catch) p.catch(function () { stopped = true; label(); });
  }
  function cut() {
    if (!film) return;
    var name = "film/rocker-" + (phone.matches ? "phone-" : "") + theme();
    var want = name + ".mp4", now = film.currentSrc || "";
    // Playing, the poster is the film's first frame. Held still, it is the ring with a slot picked.
    film.poster = name + (stopped ? "-still.webp" : "-poster.webp");
    if (now.slice(-want.length) !== want) {
      var at = film.currentTime || 0;
      film.src = want;
      film.load();
      film.addEventListener("loadedmetadata", function once() {
        film.removeEventListener("loadedmetadata", once);
        if (!stopped) { try { film.currentTime = at; } catch (e) {} }
        play();
      });
    } else if (stopped) {
      film.pause();
    } else {
      play();
    }
    label();
  }
  // A visitor who asked for less motion gets the still, and the Play button.
  if (film && stopped) { film.removeAttribute("autoplay"); film.pause(); film.load(); }
  if (toggle) {
    toggle.hidden = false;
    toggle.addEventListener("click", function () {
      stopped = !stopped;
      if (stopped) film.pause(); else play();
      label();
    });
  }

  // Theme: two fixed cells, the chosen one inverted.
  var cells = [].slice.call(document.querySelectorAll("[data-theme-set]"));
  function paint() {
    var t = theme();
    cells.forEach(function (c) { c.setAttribute("aria-pressed", String(c.getAttribute("data-theme-set") === t)); });
    cut();
  }
  cells.forEach(function (c) {
    c.addEventListener("click", function () {
      var t = c.getAttribute("data-theme-set");
      root.setAttribute("data-theme", t);
      try { localStorage.setItem("theme", t); } catch (e) {}
      paint();
    });
  });
  listen(dark, function (e) {
    if (saved()) return;
    root.setAttribute("data-theme", e.matches ? "dark" : "light");
    paint();
  });
  listen(phone, cut);
  paint();

  // The zone words in the strip: the one whose zone is on screen is latched.
  var marks = {};
  [].slice.call(document.querySelectorAll(".zones a")).forEach(function (a) { marks[a.getAttribute("href").slice(1)] = a; });
  if ("IntersectionObserver" in window) {
    var seen = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        var a = marks[entry.target.id];
        if (!a) return;
        if (entry.isIntersecting) {
          Object.keys(marks).forEach(function (k) { marks[k].removeAttribute("aria-current"); });
          a.setAttribute("aria-current", "true");
        } else if (a.getAttribute("aria-current")) {
          a.removeAttribute("aria-current");
        }
      });
    }, { rootMargin: "-40% 0px -55% 0px" });
    Object.keys(marks).forEach(function (id) { var s = document.getElementById(id); if (s) seen.observe(s); });
  }
})();
