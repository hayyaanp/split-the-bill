'use client';

import { useEffect, useState } from 'react';

/**
 * False on the server and during hydration, true after the first client commit.
 *
 * Wallet Standard discovery runs in the browser only, so its state differs from
 * the server snapshot. Gating wallet-dependent UI on this flag keeps the first
 * client render identical to the server HTML and avoids hydration mismatches.
 */
export function useMounted(): boolean {
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  return mounted;
}
