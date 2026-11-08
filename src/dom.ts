export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) {
    node.className = className;
  }
  if (text !== undefined) {
    node.textContent = text;
  }
  return node;
}

export function iconButton(
  className: string,
  label: string,
  icon: SVGElement | string,
): HTMLButtonElement {
  const button = el("button", `icon-button ${className}`);
  button.type = "button";
  button.setAttribute("aria-label", label);
  button.title = label;
  button.append(icon);
  return button;
}

/** Opened in the default browser by the listener in `main.ts`. */
export function externalLink(
  className: string,
  text: string,
  url: string,
): HTMLAnchorElement {
  const link = el("a", `external-link ${className}`, text);
  link.href = url;
  return link;
}

export function spinner(): HTMLElement {
  const node = el("span", "spinner");
  node.setAttribute("aria-hidden", "true");
  return node;
}

export function emptyState(message: string, extra?: HTMLElement): HTMLElement {
  const box = el("div", "empty-state");
  box.append(el("p", "empty-text", message));
  if (extra) {
    box.append(extra);
  }
  return box;
}

export function selectControl<T extends string>(
  options: ReadonlyArray<{ value: T; label: string }>,
  selected: T,
  onChange: (value: T) => void,
): HTMLSelectElement {
  const select = el("select", "select");
  for (const { value, label } of options) {
    const option = el("option", undefined, label);
    option.value = value;
    select.append(option);
  }
  select.value = selected;
  select.addEventListener("change", () => {
    const chosen = options.find((option) => option.value === select.value);
    // A focused select would swallow the single-key shortcuts.
    select.blur();
    if (chosen) {
      onChange(chosen.value);
    }
  });
  return select;
}

export function toggleMember<T>(set: Set<T>, value: T): void {
  if (!set.delete(value)) {
    set.add(value);
  }
}
