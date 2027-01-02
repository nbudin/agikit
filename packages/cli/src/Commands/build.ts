import { buildProject as agikitBuild } from '@agikit/napi';
import fs from 'fs';

export function buildProject(basePath: string) {
  agikitBuild(fs, basePath);
}
