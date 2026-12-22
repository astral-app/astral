import common from '../../../../../crates/paint/shaders/common.wgsl?raw';
import pictures from '../../../../../crates/paint/shaders/pictures.wgsl?raw';
import shapes from '../../../../../crates/paint/shaders/shapes.wgsl?raw';

/** Paints boxes: fills, gradients, borders and shadows with rounded corners. Shared with `astral render --gpu`. */
export const SHAPE_SHADER = `${common}\n${shapes}`;

/** Paints pictures, tinted icons and labels, fitted into rounded frames. Shared with `astral render --gpu`. */
export const IMAGE_SHADER = `${common}\n${pictures}`;
