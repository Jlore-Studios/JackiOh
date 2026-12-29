// The choice to quiet the bartender, kept on the device: their voice and their bubble, and nothing else (R9954002).

import { createDeviceFlag } from "../../settings/deviceFlag.ts";
import { QUIET_KEY } from "./config.ts";

export const bartenderQuiet = createDeviceFlag(QUIET_KEY);
