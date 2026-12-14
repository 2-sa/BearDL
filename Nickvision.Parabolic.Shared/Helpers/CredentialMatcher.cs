using Nickvision.Desktop.Keyring;
using System;
using System.Collections.Generic;

namespace Nickvision.Parabolic.Shared.Helpers;

public static class CredentialMatcher
{
    public static Credential? FindBestMatch(IEnumerable<Credential> credentials, Uri? targetUrl)
    {
        return CredentialUrlMatcher.FindBestMatch(credentials, credential => credential.Url, targetUrl);
    }
}
