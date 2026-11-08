import { el, iconButton } from "../dom";
import { t } from "../i18n";
import { icon } from "../icons";

/** Back button and title of a view opened from the topbar. */
export function viewHeader(title: string, goBack: () => void): HTMLElement {
  const header = el("div", "view-header");
  const back = iconButton("back-button", t("back"), icon("arrowLeft"));
  back.addEventListener("click", goBack);
  header.append(back, el("h2", "view-title", title));
  return header;
}
