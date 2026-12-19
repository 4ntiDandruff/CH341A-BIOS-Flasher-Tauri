const PATHS = {
  brand: "M5 3a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2H5Zm3 4h4.5a3.5 3.5 0 0 1 2.2 6.2A3.75 3.75 0 0 1 13 20H8V7Zm2.5 5h2a1.25 1.25 0 1 0 0-2.5h-2V12Zm0 5.5H13a1.5 1.5 0 0 0 0-3h-2.5v3Z",
  usb: "M12 2l3 4h-2v6.17l3-1.73V8h-1V5h4v3h-1v3.59l-5 2.89V17a2.5 2.5 0 1 1-2 0v-2.52l-5-2.89V9.83a2 2 0 1 1 2 0v.61l3 1.73V6H9l3-4Z",
  chip: "M9 2v2H7a3 3 0 0 0-3 3v2H2v2h2v2H2v2h2v2a3 3 0 0 0 3 3h2v2h2v-2h2v2h2v-2h2a3 3 0 0 0 3-3v-2h2v-2h-2v-2h2V9h-2V7a3 3 0 0 0-3-3h-2V2h-2v2h-2V2H9Zm-1 6h8v8H8V8Z",
  read: "M12 3a1 1 0 0 1 1 1v9.59l3.3-3.3 1.4 1.42-5.7 5.7-5.7-5.7 1.4-1.42 3.3 3.3V4a1 1 0 0 1 1-1ZM4 19h16v2H4v-2Z",
  write: "M12 3l5.7 5.7-1.4 1.42L13 6.83V16h-2V6.83l-3.3 3.29-1.4-1.42L12 3ZM4 19h16v2H4v-2Z",
  verify: "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm4.7 8.3-5.5 5.5a1 1 0 0 1-1.4 0l-2.5-2.5 1.4-1.4 1.8 1.79 4.8-4.79 1.4 1.4Z",
  erase: "M9 3h6l1 2h4v2H4V5h4l1-2Zm-3 6h12l-1 11a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2L6 9Z",
  blank: "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Zm2 4v10h10V7H7Z",
  bolt: "M13 2 4 14h6l-1 8 9-12h-6l1-8Z",
  lock: "M12 2a5 5 0 0 0-5 5v3H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8a2 2 0 0 0-2-2h-1V7a5 5 0 0 0-5-5Zm-3 5a3 3 0 1 1 6 0v3H9V7Z",
  unlock: "M12 2a5 5 0 0 1 5 5h-2a3 3 0 1 0-6 0v3h9a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2h1V7a5 5 0 0 1 5-5Z",
  folder: "M3 5a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5Z",
  save: "M5 3h11l3 3v13a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Zm2 2v5h8V5H7Zm0 9v5h10v-5H7Z",
  diff: "M4 5h7v14H4V5Zm9 0h7v14h-7V5Z",
  wrench: "M21.7 18.9 14.1 11.3a6 6 0 0 1-7.8-7.8l3.2 3.2 2.1-2.1-3.2-3.2a6 6 0 0 1 7.8 7.8l7.6 7.6a1.5 1.5 0 0 1-2.1 2.1Z",
  cpu: "M7 5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2H7Zm2 4h6v6H9V9Z",
  copy: "M8 4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-2v-2h2V4h-8v2H8V4ZM4 8a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8Z",
  edit: "M16.9 3.5a2.1 2.1 0 0 1 3 3L8.8 17.6 4 19l1.4-4.8L16.9 3.5Z",
};

export function svgIcon(name, sizeClass = "w-4 h-4") {
  const d = PATHS[name] || PATHS.chip;
  return `<svg class="${sizeClass} fill-current shrink-0" viewBox="0 0 24 24" aria-hidden="true"><path fill-rule="evenodd" clip-rule="evenodd" d="${d}"/></svg>`;
}

export function soicChipSvg(sizeClass = "w-14 h-14", pinClass = "text-brand") {
  return `<svg class="${sizeClass} shrink-0" viewBox="0 0 64 64" aria-hidden="true">
    <rect x="6" y="16" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="6" y="25" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="6" y="35" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="6" y="44" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="50" y="16" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="50" y="25" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="50" y="35" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="50" y="44" width="8" height="4" rx="1.5" fill="var(--bf-chip-pin)"/>
    <rect x="14" y="10" width="36" height="44" rx="6" fill="var(--bf-chip-body)"/>
    <circle cx="22" cy="18" r="2.8" class="${pinClass} fill-current"/>
    <rect x="21" y="28" width="22" height="3.2" rx="1.6" fill="var(--bf-subtle)"/>
    <rect x="21" y="35" width="14" height="2.8" rx="1.4" fill="var(--bf-dim)"/>
  </svg>`;
}

export function mountStaticIcons() {
  const brand = document.getElementById("brand-icon");
  if (brand) brand.innerHTML = svgIcon("brand", "w-6 h-6");
  const usb = document.getElementById("usb-icon");
  if (usb) usb.innerHTML = svgIcon("usb", "w-4 h-4");
  const devIcon = document.getElementById("device-chip-art");
  if (devIcon) devIcon.innerHTML = soicChipSvg("w-9 h-9");
  for (const el of document.querySelectorAll("[data-icon]")) {
    el.innerHTML = svgIcon(el.dataset.icon, "w-4 h-4");
  }
}
