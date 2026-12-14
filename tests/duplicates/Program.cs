using Nickvision.Parabolic.Shared.Helpers;
using Nickvision.Parabolic.Shared.Models;

var first = new Uri("https://example.com/watch?v=first");
var second = new Uri("https://example.com/watch?v=second");
var active = new HashSet<Uri>();
var saved = new Dictionary<Uri, string>();
var file = Path.GetTempFileName();
try
{
    Check(DuplicateDownloadDetector.Find(new[] { first }, active, saved).Count == 0, "A new URL is allowed");
    active.Add(first);
    var result = DuplicateDownloadDetector.Find(new[] { first }, active, saved);
    Check(result.Count == 1 && result[0].Reason == DuplicateDownloadReason.Active, "An active or queued URL warns");
    saved[first] = file;
    result = DuplicateDownloadDetector.Find(new[] { first }, active, saved);
    Check(result[0].Reason == DuplicateDownloadReason.Active, "Active downloads take precedence over an old file");
    active.Clear();
    result = DuplicateDownloadDetector.Find(new[] { first }, active, saved);
    Check(result.Count == 1 && result[0].Reason == DuplicateDownloadReason.Saved && result[0].Path == file, "An existing saved file warns");
    File.Delete(file);
    Check(DuplicateDownloadDetector.Find(new[] { first }, active, saved).Count == 0, "A deleted file does not warn");
    saved.Clear();
    result = DuplicateDownloadDetector.Find(new[] { first, first, first }, active, saved);
    Check(result.Count == 1 && result[0].Reason == DuplicateDownloadReason.RepeatedInRequest, "Repeated batch entries produce one warning");
    Check(DuplicateDownloadDetector.Find(new[] { first, second }, active, saved).Count == 0, "Different videos on the same site are allowed");
    active.Add(first);
    active.Add(second);
    result = DuplicateDownloadDetector.Find(new[] { first, second, first }, active, saved);
    Check(result.Count == 2 && result.All(item => item.Reason == DuplicateDownloadReason.Active), "Batch checks include each conflicting URL once");
    Check(DuplicateDownloadDetector.Find(Array.Empty<Uri>(), active, saved).Count == 0, "Empty selections are allowed");
    Check("https://www.tiktok.com/@user/video/7683926991468367121".TryExtractHttpUri(out var tiktokUri) && tiktokUri.Host == "www.tiktok.com", "Direct HTTPS URL is extracted");
    Check("شاهد هذا المقطع الرائع https://vt.tiktok.com/ZSh12345/ من تيك توك".TryExtractHttpUri(out var sharedUri) && sharedUri.ToString() == "https://vt.tiktok.com/ZSh12345/", "Social share text extracts embedded URL");
    Check("\u2066https://www.instagram.com/reel/C9abc123/\u2069".TryExtractHttpUri(out var bidiUri) && bidiUri.Host == "www.instagram.com", "Bidi-isolated URL is extracted cleanly");
    Check(!("//example.com/path".TryExtractHttpUri(out _)), "Protocol-relative string is rejected");
    Check("https://example.com/video shared description".TryExtractHttpUri(out var leadingUri) && leadingUri.AbsoluteUri == "https://example.com/video", "Leading URL excludes share description");
    Check("https://example.com/a%20b".TryExtractHttpUri(out var escapedUri) && escapedUri.AbsoluteUri == "https://example.com/a%20b", "Encoded spaces remain part of the URL");
    RunCredentialMatcherChecks();
    Console.WriteLine("Duplicate download checks passed (15 scenarios).");
    BearDL.Tests.ResourceChecks.Run();
}
finally
{
    File.Delete(file);
}

static void RunCredentialMatcherChecks()
{
    var emptyCred = new TestCredential("empty", null);
    var fileCred = new TestCredential("file", new Uri("file:///C:/batch.txt"));
    var ftpCred = new TestCredential("ftp", new Uri("ftp://example.com/video"));
    var hostCred = new TestCredential("host", new Uri("https://example.com"));
    var wwwHostCred = new TestCredential("www-host", new Uri("https://www.vimeo.com"));
    var pathShortCred = new TestCredential("path-short", new Uri("https://example.com/user"));
    var pathLongCred = new TestCredential("path-long", new Uri("https://example.com/user/vip"));
    var exactCred = new TestCredential("exact", new Uri("https://example.com/user/vip?id=42"));
    var tieFirstCred = new TestCredential("tie-first", new Uri("https://tie.example.org"));
    var tieSecondCred = new TestCredential("tie-second", new Uri("https://www.tie.example.org"));

    var invalidOnly = new[] { emptyCred, fileCred, ftpCred };
    Check(CredentialUrlMatcher.FindBestMatch(invalidOnly, c => c.Url, new Uri("https://example.com/watch")) is null, "Empty and non-HTTP(S) credentials never match");

    var all = new[] { emptyCred, fileCred, ftpCred, hostCred, wwwHostCred, pathShortCred, pathLongCred, exactCred, tieFirstCred, tieSecondCred };
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("https://example.com/user/vip?id=42"))?.Name == "exact", "Exact URL beats path prefix and host");
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("https://example.com/user/vip/ep1"))?.Name == "path-long", "Longest path prefix wins");
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("https://example.com/username/ep1"))?.Name == "host", "Path prefix respects segment boundary");
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("https://vimeo.com/12345"))?.Name == "www-host", "Normalized host ignores leading www.");
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("https://sub.example.com/watch"))?.Name == "host", "Subdomain matches parent domain");
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("https://notexample.com/watch")) is null, "Subdomain check rejects suffix without dot boundary");
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("https://tie.example.org/video"))?.Name == "tie-first", "Ties preserve first matching credential");
    Check(CredentialUrlMatcher.FindBestMatch(all, c => c.Url, new Uri("file:///C:/list.txt")) is null, "File target URL never matches");
    Console.WriteLine("Credential matcher checks passed (9 scenarios).");
}

static void Check(bool condition, string scenario)
{
    if (!condition)
    {
        throw new InvalidOperationException(scenario);
    }
}

sealed record TestCredential(string Name, Uri? Url);
