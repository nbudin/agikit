import type { setLogger } from '@agikit/napi';
import ansiColors, { bgRedBright, black, bgYellowBright, bgGreenBright } from 'ansi-colors';
import colorSupport from 'color-support';

type Logger = Parameters<typeof setLogger>[0];

export class CLILogger implements Logger {
  constructor() {
    const result = colorSupport();
    ansiColors.enabled = result && result.hasBasic;
  }

  error(message: string): void {
    console.error(`${bgRedBright(black('[ERROR]'))} ${message}`);
  }

  warn(message: string): void {
    console.warn(`${bgYellowBright(black('[WARN]'))}  ${message}`);
  }

  log(message: string): void {
    console.log(`${bgGreenBright(black('[INFO]'))}  ${message}`);
  }
}
