using System;

namespace Trellis
{
	internal sealed class TabRow
	{
		internal readonly string m_label;
		internal readonly Func<float, float, float> m_draw;
		internal readonly Func<bool> m_ownsScroll;

		internal TabRow(string label, Func<float, float, float> draw, Func<bool> ownsScroll = null)
		{
			m_label = label;
			m_draw = draw;
			m_ownsScroll = ownsScroll;
		}
	}
}
