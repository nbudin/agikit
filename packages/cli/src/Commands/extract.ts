import { extractGame as agikitExtract, ExtractOptions } from '@agikit/napi';
import fs from 'fs';

export function extractGame(srcDir: string, destRoot: string, options?: ExtractOptions): void {
  agikitExtract(fs, srcDir, destRoot, options);
}
