// SPDX-License-Identifier: Apache-2.0
// What tools/check-release.mjs gives its tests (tests/check-release.test.ts).
export declare function versionPlaces(root?: string): { where: string; version: string | null }[];
export declare function plainVersion(release: string): string | null;
export declare function releaseProblems(root?: string, release?: string, tag?: string | null): string[];
