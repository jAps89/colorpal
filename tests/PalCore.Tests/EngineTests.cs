using PalCore;
using Xunit;

namespace PalCore.Tests;

public class EngineTests
{
    [Fact]
    public void RepresentationSelection_ResolvesShaderFirst()
    {
        var rep = Engine.ChooseRepresentation(["cell-ops", "shader"]);
        Assert.Equal(RepresentationLevel.ShaderGrid, rep);
    }

    [Fact]
    public void RenderFrame_IsDeterministicForSameInputs()
    {
        var opts = new Options
        {
            Rows = 4,
            Cols = 40,
            Seed = 42,
            Frame = 1,
            Tier = Tier.Safe,
            Message = "x"
        };
        opts.Requirements.Add("cell-ops");

        var a = Engine.RenderFrame(opts);
        var b = Engine.RenderFrame(opts);

        Assert.Equal(a, b);
        Assert.Contains("static-split-grid", a);
    }
}
