export type CatalogChange = { index: string; section: string; manifest: string; base: string };

export type Digests = { files: Record<string, string> };

export type SignatureMessage = { message: string; files: Record<string, string> };

export type Signed = { files: Record<string, string>; signature: string };
