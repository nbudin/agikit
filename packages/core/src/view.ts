// Views as plain objects, as the TypeScript version of agikit described them.

import {
  buildView as buildRawView,
  readViewResource as readRawView,
  renderViewCel as renderRawViewCel,
  type RawViewCel,
} from '@agikit/napi';
import type { ColorPalette } from '../pkg/agikit_core.js';

export type ViewCelCommon = {
  celNumber: number;
  width: number;
  height: number;
  transparentColor: number;
};

export type NonMirroredViewCel = ViewCelCommon & {
  mirrored: false;
  mirroredFromLoopNumber: undefined;
  buffer: Uint8Array;
};

export type MirroredViewCel = ViewCelCommon & {
  mirrored: true;
  mirroredFromLoopNumber: number;
};

export type ViewCel = MirroredViewCel | NonMirroredViewCel;

export type ViewLoop = {
  loopNumber: number;
  cels: ViewCel[];
};

export type AGIView = {
  loops: ViewLoop[];
  description: string | undefined;
};

function toViewCel(cel: RawViewCel): ViewCel {
  const common = {
    celNumber: cel.celNumber,
    width: cel.width,
    height: cel.height,
    transparentColor: cel.transparentColor,
  };
  if (cel.mirroredFromLoopNumber != null) {
    return { ...common, mirrored: true, mirroredFromLoopNumber: cel.mirroredFromLoopNumber };
  }
  if (cel.buffer == null) {
    throw new Error(`Cel ${cel.celNumber} has no pixels`);
  }
  return { ...common, mirrored: false, mirroredFromLoopNumber: undefined, buffer: cel.buffer };
}

export function readViewResource(data: Uint8Array): AGIView {
  const view = readRawView(data);
  return {
    description: view.description,
    loops: view.loops.map((loop) => ({
      loopNumber: loop.loopNumber,
      cels: loop.cels.map(toViewCel),
    })),
  };
}

export function buildView(view: AGIView): Buffer {
  return Buffer.from(buildRawView(view));
}

export function renderViewCel(
  sourceBuffer: Uint8Array,
  transparentColor: number,
  palette: ColorPalette,
): Uint8Array {
  return renderRawViewCel(sourceBuffer, transparentColor, palette.colors);
}
