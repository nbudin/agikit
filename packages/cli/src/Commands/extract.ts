import { detectGame, ExtractConfig, ProjectConfig } from '@agikit/core';
import fs from 'fs';
import { CLILogger } from '../CLILogger';

export function extractGame(
  srcDir: string,
  destRoot: string,
  projectConfig?: ProjectConfig,
  options?: ExtractConfig,
): void {
  const project = detectGame(fs, srcDir);
  if (projectConfig) {
    project.config = projectConfig;
  }

  project.extract(destRoot, options);
}
