namespace System.Runtime.CompilerServices
{
	// unity 6 interop embeds duplicate copies
	[AttributeUsage(AttributeTargets.Class | AttributeTargets.Delegate | AttributeTargets.Interface | AttributeTargets.Method | AttributeTargets.Struct)]
	internal sealed class NullableContextAttribute : Attribute
	{
		internal readonly byte m_flag;

		internal NullableContextAttribute(byte flag)
		{
			m_flag = flag;
		}
	}
}
