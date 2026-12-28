using System;

namespace Trellis
{
	// renamed fields must pin old key
	[AttributeUsage(AttributeTargets.Field)]
	internal sealed class ConfigAttribute : Attribute
	{
		internal readonly ulong m_key;

		internal ConfigAttribute() {}

		internal ConfigAttribute(string pinned) {}

		internal ConfigAttribute(ulong key)
		{
			m_key = key;
		}
	}
}
