using System;
using UnityEngine;

namespace Trellis
{
	internal static class UiFont
	{
		internal static Func<Font> m_load;
		internal static Func<Font> m_resolved;

		internal static Font resolved => UiFont.m_resolved?.Invoke();
		internal static Font load() => UiFont.m_load?.Invoke();
	}
}
