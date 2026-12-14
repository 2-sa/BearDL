using System;
using System.Collections.Generic;

namespace Nickvision.Parabolic.Shared.Helpers;

public static class CredentialUrlMatcher
{
    public static T? FindBestMatch<T>(IEnumerable<T> items, Func<T, Uri?> urlSelector, Uri? targetUrl) where T : class
    {
        if (!TryNormalizeHttpUri(targetUrl, out var targetHost, out var targetPath, out var targetQuery))
        {
            return null;
        }
        T? bestItem = null;
        (int Tier, int SameScheme, int Specificity, int RootHostBonus)? bestScore = null;
        foreach (var item in items)
        {
            var candidateUrl = urlSelector(item);
            var score = GetMatchScore(candidateUrl, targetUrl!, targetHost, targetPath, targetQuery);
            if (!score.HasValue)
            {
                continue;
            }
            if (!bestScore.HasValue || CompareScores(score.Value, bestScore.Value) > 0)
            {
                bestScore = score.Value;
                bestItem = item;
            }
        }
        return bestItem;
    }

    internal static (int Tier, int SameScheme, int Specificity, int RootHostBonus)? GetMatchScore(Uri? credentialUrl, Uri? targetUrl)
    {
        if (!TryNormalizeHttpUri(targetUrl, out var targetHost, out var targetPath, out var targetQuery))
        {
            return null;
        }
        return GetMatchScore(credentialUrl, targetUrl!, targetHost, targetPath, targetQuery);
    }

    private static (int Tier, int SameScheme, int Specificity, int RootHostBonus)? GetMatchScore(Uri? credentialUrl, Uri targetUrl, string targetHost, string targetPath, string targetQuery)
    {
        if (!TryNormalizeHttpUri(credentialUrl, out var credHost, out var credPath, out var credQuery))
        {
            return null;
        }
        var sameScheme = string.Equals(credentialUrl!.Scheme, targetUrl.Scheme, StringComparison.OrdinalIgnoreCase) ? 1 : 0;
        if (string.Equals(credHost, targetHost, StringComparison.Ordinal))
        {
            if (sameScheme == 1 && credentialUrl.Port == targetUrl.Port && string.Equals(credPath, targetPath, StringComparison.Ordinal) && string.Equals(credQuery, targetQuery, StringComparison.Ordinal))
            {
                return (4, sameScheme, credPath.Length, 1);
            }
            if (credPath.Length > 0 && IsPathPrefixMatch(credPath, targetPath) && (string.IsNullOrEmpty(credQuery) || string.Equals(credQuery, targetQuery, StringComparison.Ordinal)))
            {
                return (3, sameScheme, credPath.Length, 1);
            }
            var isRootHost = credPath.Length == 0 && string.IsNullOrEmpty(credQuery) ? 1 : 0;
            return (2, sameScheme, credHost.Length, isRootHost);
        }
        if (targetHost.Length > credHost.Length + 1 && targetHost.EndsWith(credHost, StringComparison.Ordinal) && targetHost[targetHost.Length - credHost.Length - 1] == '.')
        {
            var isRootHost = credPath.Length == 0 && string.IsNullOrEmpty(credQuery) ? 1 : 0;
            return (1, sameScheme, credHost.Length, isRootHost);
        }
        return null;
    }

    private static bool TryNormalizeHttpUri(Uri? uri, out string normalizedHost, out string normalizedPath, out string normalizedQuery)
    {
        normalizedHost = string.Empty;
        normalizedPath = string.Empty;
        normalizedQuery = string.Empty;
        if (uri is null || !uri.IsAbsoluteUri)
        {
            return false;
        }
        if (!string.Equals(uri.Scheme, Uri.UriSchemeHttp, StringComparison.OrdinalIgnoreCase) && !string.Equals(uri.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase))
        {
            return false;
        }
        if (string.IsNullOrWhiteSpace(uri.Host))
        {
            return false;
        }
        normalizedHost = uri.Host.ToLowerInvariant();
        if (normalizedHost.StartsWith("www.", StringComparison.Ordinal) && normalizedHost.Length > 4)
        {
            normalizedHost = normalizedHost[4..];
        }
        normalizedPath = uri.AbsolutePath.TrimEnd('/');
        normalizedQuery = uri.Query;
        return true;
    }

    private static bool IsPathPrefixMatch(string prefixPath, string targetPath)
    {
        if (string.Equals(targetPath, prefixPath, StringComparison.Ordinal))
        {
            return true;
        }
        return targetPath.Length > prefixPath.Length && targetPath.StartsWith(prefixPath, StringComparison.Ordinal) && targetPath[prefixPath.Length] == '/';
    }

    private static int CompareScores((int Tier, int SameScheme, int Specificity, int RootHostBonus) left, (int Tier, int SameScheme, int Specificity, int RootHostBonus) right)
    {
        var cmp = left.Tier.CompareTo(right.Tier);
        if (cmp != 0)
        {
            return cmp;
        }
        cmp = left.Specificity.CompareTo(right.Specificity);
        if (cmp != 0)
        {
            return cmp;
        }
        cmp = left.RootHostBonus.CompareTo(right.RootHostBonus);
        if (cmp != 0)
        {
            return cmp;
        }
        return left.SameScheme.CompareTo(right.SameScheme);
    }
}
