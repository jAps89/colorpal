using System.Text;

namespace PalCore;

public enum Tier { Full, Safe, Static, Plain }
public enum SelectionPolicy { Random, Sequence, Reverse, Interval }
public enum OverflowMode { Clip, Wrap, Fill }
public enum RepresentationLevel { SegmentGrid, Ribbon, StaticSplitGrid, CharGrid, ShaderGrid }

public record Palette(string Name, List<string> Colors);
public record ColorPack(string? FgPalette, string? BgPalette, SelectionPolicy Policy, int Interval = 2)
{
    public string ChooseColor(int frame, Random rng, Palette palette)
    {
        if (palette.Colors.Count == 0) return "#ffffff";
        return Policy switch
        {
            SelectionPolicy.Random => palette.Colors[rng.Next(palette.Colors.Count)],
            SelectionPolicy.Reverse => palette.Colors[palette.Colors.Count - 1 - (frame % palette.Colors.Count)],
            SelectionPolicy.Interval => palette.Colors[(frame / Math.Max(Interval, 1)) % palette.Colors.Count],
            _ => palette.Colors[frame % palette.Colors.Count],
        };
    }
}

public record TextObject(string Text, List<ColorPack> ColorPacks, OverflowMode OverflowMode = OverflowMode.Clip);

public sealed class GridNode(string nodeId, int row, int col, int height, int width)
{
    public string NodeId { get; } = nodeId;
    public int Row { get; } = row;
    public int Col { get; } = col;
    public int Height { get; } = height;
    public int Width { get; } = width;
    public List<GridNode> Children { get; } = [];

    public void Split(Random rng, int depth)
    {
        if (depth <= 0 || Height < 2 || Width < 2) return;

        var horizontal = rng.Next(2) == 0;
        if (horizontal)
        {
            var cut = Math.Max(1, Height / 2);
            Children.Add(new GridNode($"{NodeId}.a", Row, Col, cut, Width));
            Children.Add(new GridNode($"{NodeId}.b", Row + cut, Col, Height - cut, Width));
        }
        else
        {
            var cut = Math.Max(1, Width / 2);
            Children.Add(new GridNode($"{NodeId}.a", Row, Col, Height, cut));
            Children.Add(new GridNode($"{NodeId}.b", Row, Col + cut, Height, Width - cut));
        }

        foreach (var child in Children)
            child.Split(rng, depth - 1);
    }

    public List<GridNode> Leaves()
    {
        if (Children.Count == 0) return [this];
        var list = new List<GridNode>();
        foreach (var child in Children)
            list.AddRange(child.Leaves());
        return list;
    }
}

public sealed class RenderBuffer(int rows, int cols)
{
    private readonly char[,] _cells = new char[rows, cols];
    private readonly string?[,] _fg = new string?[rows, cols];

    public int Rows { get; } = rows;
    public int Cols { get; } = cols;

    public void DrawText(int row, int col, string text, string? fg, OverflowMode overflow)
    {
        if (row < 0 || row >= Rows) return;

        if (overflow == OverflowMode.Wrap)
        {
            var r = row;
            var c = col;
            foreach (var ch in text)
            {
                if (r >= 0 && r < Rows && c >= 0 && c < Cols)
                {
                    _cells[r, c] = ch;
                    _fg[r, c] = fg;
                }

                c++;
                if (c >= Cols)
                {
                    c = 0;
                    r++;
                }

                if (r >= Rows) break;
            }

            return;
        }

        for (var i = 0; i < text.Length; i++)
        {
            var x = col + i;
            if (x >= 0 && x < Cols)
            {
                _cells[row, x] = text[i];
                _fg[row, x] = fg;
            }
            else if (overflow == OverflowMode.Fill)
            {
                break;
            }
        }
    }

    public string ToAnsi(Tier tier, int anchorRow = 1)
    {
        var sb = new StringBuilder();
        sb.Append($"\u001b[{anchorRow};1H\n");

        for (var r = 0; r < Rows; r++)
        {
            string? currentFg = null;
            for (var c = 0; c < Cols; c++)
            {
                var fg = _fg[r, c];
                if (tier != Tier.Plain && fg != currentFg)
                {
                    if (fg is null)
                    {
                        sb.Append("\u001b[39m");
                    }
                    else
                    {
                        var (rr, gg, bb) = HexToRgb(fg);
                        sb.Append(tier == Tier.Safe
                            ? $"\u001b[38;5;{RgbTo256(rr, gg, bb)}m"
                            : $"\u001b[38;2;{rr};{gg};{bb}m");
                    }

                    currentFg = fg;
                }

                var ch = _cells[r, c];
                sb.Append(ch == '\0' ? ' ' : ch);
            }

            sb.Append("\u001b[0m\n");
        }

        return sb.ToString();
    }

    public static (int r, int g, int b) HexToRgb(string color)
    {
        var s = color.Trim().TrimStart('#');
        if (s.Length != 6) return (255, 255, 255);
        return (Convert.ToInt32(s[0..2], 16), Convert.ToInt32(s[2..4], 16), Convert.ToInt32(s[4..6], 16));
    }

    public static int RgbTo256(int r, int g, int b) => 16 + 36 * (r / 51) + 6 * (g / 51) + (b / 51);
}

public static class Engine
{
    public static RepresentationLevel ChooseRepresentation(List<string> requirements)
    {
        var req = requirements.Select(r => r.Trim()).ToHashSet(StringComparer.OrdinalIgnoreCase);
        if (req.Contains("shader")) return RepresentationLevel.ShaderGrid;
        if (req.Contains("char-2d")) return RepresentationLevel.CharGrid;
        if (req.Contains("cell-ops")) return RepresentationLevel.StaticSplitGrid;
        if (req.Contains("intra-line")) return RepresentationLevel.Ribbon;
        return RepresentationLevel.SegmentGrid;
    }

    public static string RenderFrame(Options options)
    {
        var rng = new Random(options.Seed);
        var root = new GridNode("root", 0, 0, options.Rows, options.Cols);
        root.Split(rng, 2);
        var leaves = root.Leaves();

        var palettes = DefaultPalettes().ToDictionary(p => p.Name, StringComparer.OrdinalIgnoreCase);
        var cp = new ColorPack("aurora", null, SelectionPolicy.Interval, 2);
        var txt = new TextObject(options.Message, [cp], OverflowMode.Wrap);
        var rep = ChooseRepresentation(options.Requirements);
        var rb = new RenderBuffer(options.Rows, options.Cols);

        for (var i = 0; i < leaves.Count; i++)
        {
            var leaf = leaves[i];
            var palette = palettes[cp.FgPalette ?? "mono"];
            var color = cp.ChooseColor(options.Frame + i, rng, palette);
            var content = $"[{ToKebab(rep)}] {txt.Text} #{i}";
            rb.DrawText(leaf.Row, leaf.Col, content[..Math.Min(content.Length, leaf.Width)], color, txt.OverflowMode);
        }

        return rb.ToAnsi(options.Tier);
    }

    public static List<Palette> DefaultPalettes() =>
    [
        new Palette("aurora", ["#70d6ff", "#ff70a6", "#ffd670", "#e9ff70"]),
        new Palette("mono", ["#dddddd"])
    ];

    public static string ToKebab(RepresentationLevel level) => level switch
    {
        RepresentationLevel.SegmentGrid => "segment-grid",
        RepresentationLevel.Ribbon => "ribbon",
        RepresentationLevel.StaticSplitGrid => "static-split-grid",
        RepresentationLevel.CharGrid => "char-grid",
        RepresentationLevel.ShaderGrid => "shader-grid",
        _ => "segment-grid"
    };
}

public sealed class Options
{
    public string Command { get; set; } = "frame";
    public Tier Tier { get; set; } = Tier.Full;
    public int Seed { get; set; } = 1337;
    public int Frame { get; set; } = 0;
    public int Rows { get; set; } = 8;
    public int Cols { get; set; } = 80;
    public string Message { get; set; } = "pal deterministic frame";
    public int Fps { get; set; } = 12;
    public double Seconds { get; set; } = 0;
    public List<string> Requirements { get; } = [];
}

static class Cli
{
    public static int Main(string[] args)
    {
        var options = Parse(args);
        options.Tier = DetectTier(options.Tier, args.Contains("--tier", StringComparer.OrdinalIgnoreCase));

        return options.Command.ToLowerInvariant() switch
        {
            "frame" => Frame(options),
            "render" => Frame(options),
            "play" => Play(options),
            "info" => Info(),
            _ => Fail($"Unknown command '{options.Command}'")
        };
    }

    private static Options Parse(string[] args)
    {
        var o = new Options();
        if (args.Length > 0 && !args[0].StartsWith("--", StringComparison.Ordinal))
            o.Command = args[0];

        for (var i = 0; i < args.Length; i++)
        {
            var arg = args[i];
            string Next() => i + 1 < args.Length ? args[++i] : throw new ArgumentException($"Missing value for {arg}");

            switch (arg)
            {
                case "--tier": o.Tier = ParseTier(Next()); break;
                case "--seed": o.Seed = int.Parse(Next()); break;
                case "--frame": o.Frame = int.Parse(Next()); break;
                case "--rows": o.Rows = Math.Max(1, int.Parse(Next())); break;
                case "--cols": o.Cols = Math.Max(1, int.Parse(Next())); break;
                case "--message": o.Message = Next(); break;
                case "--fps": o.Fps = Math.Max(1, int.Parse(Next())); break;
                case "--seconds": o.Seconds = Math.Max(0, double.Parse(Next())); break;
                case "--requirement": o.Requirements.Add(Next()); break;
            }
        }

        return o;
    }

    private static Tier ParseTier(string value) => value.ToLowerInvariant() switch
    {
        "full" => Tier.Full,
        "safe" => Tier.Safe,
        "static" => Tier.Static,
        "plain" => Tier.Plain,
        _ => Tier.Full,
    };

    private static Tier DetectTier(Tier parsed, bool explicitTier)
    {
        if (explicitTier) return parsed;
        if (Console.IsOutputRedirected) return Tier.Static;

        var colorTerm = (Environment.GetEnvironmentVariable("COLORTERM") ?? string.Empty).ToLowerInvariant();
        var term = (Environment.GetEnvironmentVariable("TERM") ?? string.Empty).ToLowerInvariant();

        if (colorTerm.Contains("truecolor") || colorTerm.Contains("24bit")) return Tier.Full;
        if (term.Contains("256")) return Tier.Safe;
        return Tier.Plain;
    }

    private static int Frame(Options o)
    {
        Console.Write(Engine.RenderFrame(o));
        return 0;
    }

    private static int Play(Options o)
    {
        if (o.Tier is Tier.Static or Tier.Plain)
            return Frame(o);

        Console.Write("\u001b[?1049h\u001b[2J");
        var start = DateTime.UtcNow;

        try
        {
            while (true)
            {
                Console.Write(Engine.RenderFrame(o));
                if (Console.KeyAvailable)
                {
                    var key = Console.ReadKey(intercept: true);
                    if (key.Key is ConsoleKey.Q or ConsoleKey.Escape) break;
                }

                o.Frame++;
                if (o.Seconds > 0 && (DateTime.UtcNow - start).TotalSeconds >= o.Seconds) break;
                Thread.Sleep(Math.Max(1, 1000 / o.Fps));
            }
        }
        finally
        {
            Console.Write("\u001b[0m\u001b[?1049l");
        }

        return 0;
    }

    private static int Info()
    {
        Console.WriteLine("{" );
        Console.WriteLine("  \"engine\": \"palcore\",");
        Console.WriteLine("  \"version\": \"0.2.0\",");
        Console.WriteLine("  \"modes\": [\"frame\", \"play\", \"render\", \"info\"],");
        Console.WriteLine("  \"tiers\": [\"full\", \"safe\", \"static\", \"plain\"],");
        Console.WriteLine("  \"deterministic\": true");
        Console.WriteLine("}");
        return 0;
    }

    private static int Fail(string msg)
    {
        Console.Error.WriteLine(msg);
        return 2;
    }
}

return Cli.Main(args);
