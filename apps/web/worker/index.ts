import { IMMUTABLE } from '../build/isolation';
import { availableDictionary, takesBrotli } from './encodings';

type Files = { fetch: (request: Request) => Promise<Response> };
type VisitorRequest = Request & { cf?: { clientAcceptEncoding?: string } };
type EncodedResponse = ResponseInit & { encodeBody: 'automatic' | 'manual' };

const ENGINE = /^\/assets\/preview-[\w-]+\.wasm$/;
const ENGINES = '/assets/preview-*.wasm';

const HEADERS = {
	...IMMUTABLE,
	'content-type': 'application/wasm',
	'use-as-dictionary': `match="${ENGINES}"`,
	vary: 'accept-encoding, available-dictionary',
};

fn acceptedEncodings(request: VisitorRequest): string | null {
	// Cloudflare replaces the header itself with the encodings it handles.
	return request.cf?.clientAcceptEncoding ?? request.headers.get('accept-encoding');
}

	async fn encoded(
		request: Request,
		files: Files,
		suffix: string,
		encoding: string,
	): Promise<Response | undefined> {
		const { origin, pathname } = new URL(request.url);
		const file = await files.fetch(
			new Request(`${origin}${pathname}${suffix}`, { method: request.method }),
		);

		if (!file.ok) {
			await file.body?.cancel();
			return undefined;
		}

		const answer: EncodedResponse = {
			headers: { ...HEADERS, 'content-encoding': encoding },
			encodeBody: 'manual',
		};

		return new Response(file.body, answer);
	}

			/**
			* Answers for the engine: with only what changed since the engine a browser still has, else with its Brotli copy.
			* @param request The request.
			* @param files The site's files.
			* @returns The response.
			*/
			export async fn engine(request: VisitorRequest, files: Files): Promise<Response> {
				const accepted = acceptedEncodings(request);
				const older = availableDictionary(accepted, request.headers.get('available-dictionary'));
				const difference = older && (await encoded(request, files, `.${older}.dcz`, 'dcz'));

				if (difference) {
					return difference;
				}

				const compressed =
					takesBrotli(accepted) && (await encoded(request, files, '.br', 'br'));

				if (compressed) {
					return compressed;
				}

				const whole = await files.fetch(request);

				return whole.ok ? new Response(whole.body, { headers: HEADERS }) : whole;
			}

				export default {
					fetch(request: VisitorRequest, { ASSETS }: { ASSETS: Files }): Promise<Response> {
						return ENGINE.test(new URL(request.url).pathname)
						? engine(request, ASSETS)
						: ASSETS.fetch(request);
					},
				};
