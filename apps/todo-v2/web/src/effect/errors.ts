import { Schema } from "effect"

export class DaemonOffline extends Schema.TaggedError<DaemonOffline>()("DaemonOffline", {
  url: Schema.String,
  message: Schema.String,
  cause: Schema.Defect(),
}) {}

export class Unauthorized extends Schema.TaggedError<Unauthorized>()("Unauthorized", {
  url: Schema.String,
  message: Schema.String,
}) {}

export class ProtocolError extends Schema.TaggedError<ProtocolError>()("ProtocolError", {
  message: Schema.String,
}) {}

export class RpcError extends Schema.TaggedError<RpcError>()("RpcError", {
  code: Schema.String,
  message: Schema.String,
}) {}

export type TodoClientError =
  | DaemonOffline
  | Unauthorized
  | ProtocolError
  | RpcError

export const formatClientError = (error: TodoClientError): string => {
  switch (error._tag) {
    case "DaemonOffline":
      return `Daemon unreachable (${error.url}): ${error.message}`
    case "Unauthorized":
      return `Authentication rejected (${error.url}): check your bearer token`
    case "ProtocolError":
      return `Protocol mismatch: ${error.message}`
    case "RpcError":
      return `${error.message} [${error.code}]`
  }
}
