import { Project } from '@agikit/core';
import fs from 'fs';
import { CLILogger } from '../CLILogger';

export function buildProject(basePath: string) {
  const project = new Project(fs, basePath);
  project.build();
}
