// Runs a core call the user asked for: a rejection (the device is busy, no
// channel is enabled) becomes an error toast, never a modal or a crash.
import { toast } from "../ui";
export function messageOf(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) return String((error as { message: unknown }).message);
  return String(error);
}
export function act(call: Promise<unknown> | undefined): void {
  call?.catch((e) => toast.error(messageOf(e)));
}
