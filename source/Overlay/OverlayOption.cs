namespace Trellis
{
	internal sealed class OverlayOption
	{
		internal readonly string m_label;
		internal readonly bool m_on;
		internal readonly int m_legacySlot;

		internal OverlayOption(string label, bool on, int legacySlot)
		{
			m_label = label;
			m_on = on;
			m_legacySlot = legacySlot;
		}
	}
}
