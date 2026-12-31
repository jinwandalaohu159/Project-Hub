import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import TextMenuHost from "../components/TextMenuHost.vue";
import { suppressBrowserChrome } from "../utils/browserChrome";

suppressBrowserChrome();

const rightClick = (target: Element) => {
  const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
  target.dispatchEvent(event);
  return event;
};
const press = (init: KeyboardEventInit) => {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  document.body.dispatchEvent(event);
  return event;
};

describe("no browser showing through", () => {
  let host: ReturnType<typeof mount>;
  beforeEach(() => {
    document.body.innerHTML = '<div id="blank"></div><input id="field" value="hello" /><input id="tick" type="checkbox" />';
    host = mount(TextMenuHost, { attachTo: document.body });
  });
  afterEach(() => host.unmount());
  const menu = () => document.querySelector(".context-menu");

  // Guards: the web view's own menu (back, refresh, inspect) appearing anywhere again.
  it("never opens the browser menu, and none at all where there is no text", async () => {
    for (const id of ["blank", "tick"]) {
      expect(rightClick(document.getElementById(id)!).defaultPrevented).toBe(true);
      await host.vm.$nextTick();
      expect(menu()).toBeNull();
    }
  });

  // Guards: losing "paste" by mouse in text fields along with the browser menu.
  it("offers its own menu in text fields and pastes into them", async () => {
    const field = document.getElementById("field") as HTMLInputElement;
    vi.stubGlobal("navigator", { clipboard: { readText: async () => "pasted" } });
    const execCommand = vi.fn();
    document.execCommand = execCommand;
    expect(rightClick(field).defaultPrevented).toBe(true);
    await host.vm.$nextTick();
    const entries = [...menu()!.querySelectorAll("button")];
    expect(entries).toHaveLength(4);
    entries[2].click();
    await vi.waitFor(() => expect(execCommand).toHaveBeenCalledWith("insertText", false, "pasted"));
    expect(document.activeElement).toBe(field);
    vi.unstubAllGlobals();
  });

  // Guards: browser shortcuts printing or searching the page, and typing or copying being blocked.
  it("drops browser shortcuts only", () => {
    expect(press({ key: "p", ctrlKey: true }).defaultPrevented).toBe(true);
    expect(press({ key: "f", ctrlKey: true }).defaultPrevented).toBe(true);
    expect(press({ key: "c", ctrlKey: true }).defaultPrevented).toBe(false);
    expect(press({ key: "v", ctrlKey: true }).defaultPrevented).toBe(false);
    expect(press({ key: "p" }).defaultPrevented).toBe(false);
  });
});
