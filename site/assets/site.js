/* GamingDen site: menu, colour theme, and films that respect reduced motion. No dependencies. */
(function () {
  'use strict';
  var root = document.documentElement;

  // ---- menu (small screens) ----
  var toggle = document.querySelector('.menu-toggle');
  var nav = document.getElementById('site-nav');
  if (toggle && nav) {
    toggle.addEventListener('click', function () {
      var open = toggle.getAttribute('aria-expanded') === 'true';
      toggle.setAttribute('aria-expanded', String(!open));
      nav.classList.toggle('open', !open);
    });
    document.addEventListener('keydown', function (e) {
      if (e.key === 'Escape' && nav.classList.contains('open')) {
        toggle.setAttribute('aria-expanded', 'false');
        nav.classList.remove('open');
        toggle.focus();
      }
    });
  }

  // ---- theme: automatic (the system's), light, dark ----
  var themeButton = document.querySelector('.theme-toggle');
  var order = ['auto', 'light', 'dark'];
  var names = { auto: 'Auto', light: 'Light', dark: 'Dark' };
  function current() { return root.getAttribute('data-theme') || 'auto'; }
  function show() {
    if (!themeButton) return;
    var t = current();
    themeButton.querySelector('.theme-text').textContent = names[t];
    themeButton.setAttribute('aria-label', 'Colour theme: ' + names[t].toLowerCase() + '. Change theme');
  }
  if (themeButton) {
    themeButton.addEventListener('click', function () {
      var next = order[(order.indexOf(current()) + 1) % order.length];
      if (next === 'auto') root.removeAttribute('data-theme'); else root.setAttribute('data-theme', next);
      try { if (next === 'auto') localStorage.removeItem('gd-theme'); else localStorage.setItem('gd-theme', next); } catch (e) {}
      show();
    });
    show();
  }

  // ---- films: a film marked data-autoplay plays silently in view, unless the reader
  //      asked for reduced motion; then it stays a still with controls. ----
  var reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  var films = document.querySelectorAll('video[data-autoplay]');
  if (!reduce && films.length && 'IntersectionObserver' in window) {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        var v = entry.target;
        if (entry.isIntersecting) { v.muted = true; v.loop = true; var p = v.play(); if (p && p.catch) p.catch(function () {}); }
        else { v.pause(); }
      });
    }, { threshold: 0.35 });
    films.forEach(function (v) { io.observe(v); });
  }
})();
