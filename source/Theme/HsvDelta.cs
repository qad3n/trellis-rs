using UnityEngine;

namespace Trellis
{
	internal readonly record struct HsvDelta(float sat, float val)
	{
		// unity RGBToHSV gives every grey hue 0
		internal Color apply(float h, float s, float v) => ColorMath.fromHsv(h, FastMath.clamp01(s + (sat > 0f ? sat * s : sat)), FastMath.clamp01(v + val), 1f);
	}
}
