using WriteMoreBetter;
using Xunit;

namespace WriteMoreBetter.Tests;

// Mirrors the Swift package's README example and CheckerTests: load the English data, check a
// paragraph, and find a known LanguageTool hit at the right UTF-16 offsets. WMB_DATA_DIR names
// the directory holding en_tokenizer.bin and en_rules.bin.
public sealed class SmokeTests : IDisposable
{
    private readonly Checker _checker;

    public SmokeTests()
    {
        var data = Environment.GetEnvironmentVariable("WMB_DATA_DIR");
        Assert.False(string.IsNullOrEmpty(data), "set WMB_DATA_DIR to the directory with en_tokenizer.bin and en_rules.bin");
        _checker = new Checker(
            tokenizerPath: Path.Combine(data!, "en_tokenizer.bin"),
            rulesPath: Path.Combine(data!, "en_rules.bin"),
            spellVariant: "en_US");
    }

    public void Dispose() => _checker.Dispose();

    [Fact]
    public void FindsKnownGrammarErrorAtUtf16Offsets()
    {
        // The emoji (a surrogate pair), curly quotes, curly apostrophe, em dash, ellipsis and
        // U+2028 before the error shift UTF-8 and UTF-16 offsets apart, so a byte or scalar
        // offset would land on the wrong text.
        const string text = "😀 “Zoë’s goin’—again…”\u2028She was not been here since Monday.";
        var suggestions = _checker.Check(text);

        var hit = Assert.Single(suggestions, s => s.Replacements.Contains("has not been"));
        Assert.Equal("GRAMMAR/BEEN_PART_AGREEMENT/5", hit.Source);
        Assert.Equal("was not been", text.Substring((int)hit.Start, (int)(hit.End - hit.Start)));
        Assert.False(string.IsNullOrEmpty(hit.Message));
    }

    [Fact]
    public void SpellingUsesTheRequestedVariant()
    {
        var suggestions = _checker.Check("She walkd home through the rain.");
        Assert.Contains(suggestions, s => s.Replacements.Contains("walked"));
    }

    [Fact]
    public void UnknownProfileThrowsCheckException()
    {
        var data = Environment.GetEnvironmentVariable("WMB_DATA_DIR")!;
        Assert.Throws<CheckException.UnknownProfile>(() => new Checker(
            Path.Combine(data, "en_tokenizer.bin"),
            Path.Combine(data, "en_rules.bin"),
            null,
            "no-such-profile"));
    }
}
