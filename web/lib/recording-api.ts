import { getSdk } from "../generated/recording/recordings";
import { graphql } from "./client";

export const recordingApi = getSdk(<R>(document: string, variables?: unknown) =>
  graphql<R>(document, variables as Record<string, unknown> | undefined),
);
