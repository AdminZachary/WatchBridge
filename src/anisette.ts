import { useStore } from "./StoreContext";

// Keep saved choices, including retired presets, available as custom URLs.
// Only a missing preference selects the first server. Never fail over silently.
export const anisetteServers = [
  { value: "new.ani.sidestore.io", label: "SideStore" },
  { value: "ani.iloader.app", label: "iLoader" },
  { value: "mac-ani.jkcoxson.com", label: "Jkcoxson Mac" },
  { value: "ani3.stikstore.app", label: "StikStore" },
  { value: "ani2.iloader.app", label: "iLoader 2" },
].map(({ value, label }) => ({ value, label: `${label} (${value})` }));

export function useAnisetteServer() {
  return useStore<string>("anisetteServer", anisetteServers[0].value);
}
