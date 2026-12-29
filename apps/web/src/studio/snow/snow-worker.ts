import { Snowfall, type View } from './snowfall';

	/** What the page tells the snow: its canvas once, then what is on screen and whether it falls. */
			export type SnowNews = { canvas?: OffscreenCanvas; view: View; falling: boolean };

		let snowfall: Snowfall | undefined;
		let isFalling = false;

		self.addEventListener('message', ({ data }: MessageEvent<SnowNews>) => {
			const context = data.canvas?.getContext('2d');

			if (context) {
				snowfall = new Snowfall(context, data.view);
			}

			snowfall?.show(data.view);

			if (data.falling === isFalling) {
				return;
			}

			isFalling = data.falling;

			if (isFalling) {
				snowfall?.start();
		} else {
				snowfall?.stop();
			}
		});
