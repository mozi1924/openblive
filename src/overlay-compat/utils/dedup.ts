export class BoundedIdDeduplicator {
  private readonly maxSize: number;
  private readonly seenIds = new Set<string>();

  constructor(maxSize = 5000) {
    this.maxSize = Math.max(1, maxSize);
  }

  /**
   * Returns true if the message should be processed (either its ID is new, or
   * no non-empty ID is present), and false if the exact same non-empty ID has
   * already been seen. Never compares message text.
   */
  markIfNew(id: unknown): boolean {
    if (typeof id !== "string") {
      return true;
    }
    const normalized = id.trim();
    if (!normalized) {
      return true;
    }
    if (this.seenIds.has(normalized)) {
      return false;
    }
    this.seenIds.add(normalized);
    if (this.seenIds.size > this.maxSize) {
      const oldest = this.seenIds.values().next().value;
      if (oldest !== undefined) {
        this.seenIds.delete(oldest);
      }
    }
    return true;
  }

  clear() {
    this.seenIds.clear();
  }
}
