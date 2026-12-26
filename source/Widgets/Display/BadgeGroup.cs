namespace Trellis
{
	internal readonly struct BadgeGroup
	{
		internal const int kNone = -1;

		internal readonly string m_prefix;

		internal BadgeGroup(string prefix)
		{
			m_prefix = prefix;
		}
	}
}
