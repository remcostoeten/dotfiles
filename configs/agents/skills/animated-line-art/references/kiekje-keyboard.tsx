import { useState, type KeyboardEvent } from "react";

import { EDITOR_KEYS, LINKS, OVERLAY_KEYS, type Key, type KeyDemo } from "@/kiekje/content";

import { useDrawn } from "./art";
import { Icon } from "./icons";
import { KeyboardArt } from "./keyboard-art";

type ListProps = {
  title: string;
  keys: Key[];
  onDemo: (demo: KeyDemo | null) => void;
};

const NAMES: Record<string, string> = {
  Print: "printscreen",
  Esc: "escape",
  Arrows: "arrow",
  Space: " ",
};

function tokens(item: Key) {
  return item.keys.map((key) => {
    if (key === "1–7") return "digit";
    return (NAMES[key] ?? key).toLowerCase();
  });
}

function pressed(event: KeyboardEvent) {
  const key = event.key.toLowerCase();
  const parts: string[] = [];
  if (event.ctrlKey) parts.push("ctrl");
  if (event.shiftKey && key !== "shift") parts.push("shift");
  if (key.startsWith("arrow")) parts.push("arrow");
  else if (/^[1-7]$/.test(key)) parts.push("digit");
  else parts.push(key);
  return parts;
}

function matches(item: Key, parts: string[]) {
  const wanted = tokens(item);
  if (wanted.includes("arrow") && wanted.includes(" ")) {
    return parts.length === 1 && (parts[0] === "arrow" || parts[0] === " ");
  }
  return wanted.length === parts.length && wanted.every((token) => parts.includes(token));
}

function KeyList({ title, keys, onDemo }: ListProps) {
  function onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    const parts = pressed(event);
    const hit = keys.find((item) => matches(item, parts));
    if (!hit) return;
    event.preventDefault();
    onDemo(hit.demo);
  }

  return (
    <div className="kk-keys">
      <h3>{title}</h3>
      <ul>
        {keys.map((item) => (
          <li key={item.action}>
            <button
              type="button"
              className="kk-key-row"
              onPointerEnter={() => onDemo(item.demo)}
              onPointerLeave={() => onDemo(null)}
              onFocus={() => onDemo(item.demo)}
              onBlur={() => onDemo(null)}
              onKeyDown={onKeyDown}
            >
              <span className="kk-key-caps">
                {item.keys.map((key) => (
                  <kbd key={key} className="kk-kbd">
                    {key}
                  </kbd>
                ))}
              </span>
              <span className="kk-key-what">{item.action}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function Keyboard() {
  const drawn = useDrawn<HTMLDivElement>(0.2, 8, 600);
  const [demo, setDemo] = useState<KeyDemo | null>(null);

  return (
    <section id="keyboard" className="kk-section" aria-labelledby="keyboard-title">
      <div className="kk-container">
        <header className="kk-section-head">
          <h2 id="keyboard-title">Every step works from the keyboard</h2>
          <p>
            A hint bar on the overlay lists the keys and hides with <kbd className="kk-kbd">?</kbd>.
            Shortcuts and tool letters can be changed in Settings. Hover a row, or focus it and
            press the key, to see what it does.
          </p>
        </header>
        <div ref={drawn} className="kk-drawn kk-keyboard">
          <div className="kk-surface kk-keys-scene" data-demo={demo ?? undefined}>
            <KeyboardArt />
          </div>
          <div className="kk-keys-lists">
            <KeyList title="On the overlay" keys={OVERLAY_KEYS} onDemo={setDemo} />
            <KeyList title="In the editor" keys={EDITOR_KEYS} onDemo={setDemo} />
          </div>
        </div>
        <a className="kk-link" href={LINKS.keys}>
          Every key
          <Icon name="arrow" size={14} />
        </a>
      </div>
    </section>
  );
}
