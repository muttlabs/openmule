// Builds the shared sidebar + top bar for the static mockups.
// ?theme=dark switches the palette.
(function () {
  const theme = new URLSearchParams(location.search).get("theme") || "light";
  document.documentElement.dataset.theme = theme;
  const i = (p) => `<svg viewBox="0 0 24 24" aria-hidden="true">${p}</svg>`;
  const icons = {
    transfers: i('<path d="M7 4v13M3.5 13.5 7 17l3.5-3.5M17 20V7M13.5 10.5 17 7l3.5 3.5"/>'),
    search: i('<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.2-4.2"/>'),
    library: i('<path d="M4 5h6v14H4zM12 5h3v14h-3zM17.5 5.5l2.9.8-3.6 13.4-2.9-.8z"/>'),
    network: i('<circle cx="12" cy="12" r="2.2"/><circle cx="5" cy="6" r="1.8"/><circle cx="19" cy="6" r="1.8"/><circle cx="6" cy="19" r="1.8"/><circle cx="18" cy="18" r="1.8"/><path d="M6.4 7.2 10.3 10.6M17.6 7.2l-3.9 3.4M7.4 17.7l3-4M16.6 16.7l-3-3.2"/>'),
    stats: i('<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>'),
    settings: i('<circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>'),
  };
  const page = document.body.dataset.page;
  const link = (id, label, count) =>
    `<a href="${id}.html?theme=${theme}" ${id === page ? 'aria-current="page"' : ""}>${icons[id]}${label}${count ? `<span class="count">${count}</span>` : ""}</a>`;
  const mark = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" role="img" aria-label="openmule logo option A: Trailhead">    <rect width="128" height="128" rx="30" fill="#0E7C7B"/>  <g fill="#F4FBFA">    <path d="M46 56 C32 42 32 20 37 7 C50 15 62 34 62 52 Z"/>    <path d="M82 56 C96 42 96 20 91 7 C78 15 66 34 66 52 Z"/>    <path d="M38 60 C38 44 90 44 90 60 L84 94 C81 112 47 112 44 94 Z"/>  </g>  <g fill="#0E7C7B">    <path d="M51 46 C43 37 42 26 43 18 C49 24 54 34 54 44 Z" opacity=".35"/>    <path d="M77 46 C85 37 86 26 85 18 C79 24 74 34 74 44 Z" opacity=".35"/>    <circle cx="53" cy="66" r="4"/>    <circle cx="75" cy="66" r="4"/>    <ellipse cx="57" cy="96" rx="3.2" ry="4.4"/>    <ellipse cx="71" cy="96" rx="3.2" ry="4.4"/>  </g></svg>';
  const nav = `
  <nav class="nav" aria-label="Main">
    <div class="brand">${mark}<b>openmule</b></div>
    ${link("transfers", "Transfers", "7")}
    ${link("search", "Search")}
    ${link("library", "Library", "1,284")}
    ${link("network", "Network")}
    ${link("stats", "Statistics")}
    <div class="spacer"></div>
    ${link("settings", "Settings")}
    <div class="meters">
      <div class="meter"><span class="dir down">↓</span><strong>4.8 MB/s</strong><small>of 12.5 MB/s</small></div>
      <div class="meter"><span class="dir up">↑</span><strong>1.1 MB/s</strong><small>12 upload slots · 214 waiting</small></div>
      <div class="netstate"><span class="pill ed2k">eD2K High ID</span><span class="pill kad">Kad open</span></div>
    </div>
  </nav>`;
  const top = `
  <header class="topbar">
    <label class="addbox">${i('<path d="M12 5v14M5 12h14"/>')}<span>Paste an ed2k or magnet link, or type to search…</span><kbd>⌘K</kbd></label>
    <div class="right">
      <button class="icon-btn" aria-label="Pause all">${i('<path d="M9 6v12M15 6v12"/>')}</button>
      <button class="icon-btn" aria-label="Notifications">${i('<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5h4"/>')}</button>
    </div>
  </header>`;
  const main = document.querySelector("main");
  const app = document.createElement("div");
  app.className = "app";
  app.innerHTML = nav + `<div class="main">${top}</div>`;
  app.querySelector(".main").appendChild(main);
  document.body.prepend(app);
})();
