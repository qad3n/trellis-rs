using System;

namespace Trellis
{
	internal sealed class SelectionOwner
	{
		private readonly Action m_clear;

		internal SelectionOwner(Action clear) => m_clear = clear;

		internal void clear() => m_clear();
	}
}
