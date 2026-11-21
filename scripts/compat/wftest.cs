// A .NET program with a Windows Forms window, for justOS's check of Wine
// Mono (scripts/test-win3d.sh): a green form (20b060) with a label and a
// button, which closes itself after the seconds given (default 20).
//
//   wftest [seconds]
//
// It prints the runtime's version when the form is shown, and the colour
// of a pixel of the form drawn into a bitmap (DrawToBitmap):
//
//   wftest: .NET 4.0.30319.42000 form 300x200 shown
//   wftest: pixel 20b060
//
// Build (in Wine, with Wine Mono's compiler):
//   wine64 mcs.exe -target:exe -r:System.Windows.Forms.dll -r:System.Drawing.dll wftest.cs
using System;
using System.Drawing;
using System.Windows.Forms;

class WfTest : Form
{
    WfTest(int seconds)
    {
        Text = "wftest";
        ClientSize = new Size(300, 200);
        BackColor = Color.FromArgb(0x20, 0xb0, 0x60);
        Controls.Add(new Label { Text = "Ciao da .NET", Location = new Point(20, 20), AutoSize = true, ForeColor = Color.White });
        var button = new Button { Text = "Chiudi", Location = new Point(20, 140), Size = new Size(100, 30), BackColor = SystemColors.Control };
        button.Click += (s, e) => Close();
        Controls.Add(button);
        var timer = new Timer { Interval = seconds * 1000 };
        timer.Tick += (s, e) => Close();
        timer.Start();
        Shown += (s, e) =>
        {
            Console.WriteLine("wftest: .NET " + Environment.Version + " form " + ClientSize.Width + "x" + ClientSize.Height + " shown");
            using (var bmp = new Bitmap(Width, Height))
            {
                DrawToBitmap(bmp, new Rectangle(0, 0, Width, Height));
                Point at = PointToScreen(new Point(250, 100));
                Color c = bmp.GetPixel(at.X - Left, at.Y - Top);
                Console.WriteLine("wftest: pixel {0:x2}{1:x2}{2:x2}", c.R, c.G, c.B);
            }
        };
    }

    [STAThread]
    static void Main(string[] args)
    {
        int seconds = args.Length > 0 ? int.Parse(args[0]) : 20;
        Application.Run(new WfTest(seconds));
        Console.WriteLine("wftest: closed");
    }
}
