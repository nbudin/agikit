import {
  ColorPalette,
  egaPalette,
  getAGICommands,
  getAGICommandsByName,
  getDefaultPenSettings,
  getDefaultProjectConfig,
  getTestCommands,
  getTestCommandsByName,
} from '../pkg/agikit_core.js';

export const EGAPalette: ColorPalette = egaPalette();
export * from '../pkg/agikit_core.js';

// These have moved to the napi bindings, and replace the exports of the same names above
export { buildView, readViewResource, renderViewCel } from './view.js';
export type {
  AGIView,
  MirroredViewCel,
  NonMirroredViewCel,
  ViewCel,
  ViewCelCommon,
  ViewLoop,
} from './view.js';

export const agiCommands = getAGICommands();
export const testCommands = getTestCommands();
export const agiCommandsByName = getAGICommandsByName();
export const testCommandsByName = getTestCommandsByName();
export const DefaultProjectConfig = getDefaultProjectConfig();
export const DEFAULT_PEN_SETTINGS = getDefaultPenSettings();
