export class UnreachableError extends Error {
  public constructor(value: never) {
    super(`unhandled variant: ${JSON.stringify(value)}`);
    this.name = 'UnreachableError';
  }
}

export function assertNever(value: never): never {
  throw new UnreachableError(value);
}
