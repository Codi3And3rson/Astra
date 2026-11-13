// Headless Windows PowerShell host. This process MUST already be in AppContainer.
using System;
using System.Globalization;
using System.IO;
using System.Management.Automation;
using System.Management.Automation.Host;
using System.Management.Automation.Runspaces;
using System.Runtime.InteropServices;
using System.Text;

sealed class Host : PSHost {
    internal int ExitCode;
    readonly Guid id = Guid.NewGuid();
    public override Guid InstanceId { get { return id; } }
    public override string Name { get { return "Astra isolated PowerShell"; } }
    public override Version Version { get { return new Version(1, 0); } }
    public override PSHostUserInterface UI { get { return null; } }
    public override CultureInfo CurrentCulture { get { return CultureInfo.InvariantCulture; } }
    public override CultureInfo CurrentUICulture { get { return CultureInfo.InvariantCulture; } }
    public override void SetShouldExit(int code) { ExitCode = code; }
    public override void EnterNestedPrompt() { throw new NotSupportedException("Interactive prompts disabled"); }
    public override void ExitNestedPrompt() { throw new NotSupportedException("Interactive prompts disabled"); }
    public override void NotifyBeginApplication() {}
    public override void NotifyEndApplication() {}
}

static class Program {
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError=true)] static extern bool GetTokenInformation(IntPtr token, int kind, out int value, int size, out int returned);
    static int Main(string[] args) {
        using (var output = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush=true })
        using (var errors = new StreamWriter(Console.OpenStandardError(), new UTF8Encoding(false)) { AutoFlush=true }) {
            try {
                IntPtr token;
                if (!OpenProcessToken(GetCurrentProcess(), 8, out token)) throw new Exception("token unavailable");
                int container, size;
                bool allowed = GetTokenInformation(token, 29, out container, 4, out size) && container != 0;
                CloseHandle(token);
                if (!allowed) throw new Exception("PowerShell host requires AppContainer");
                if (args.Length != 2 || args[0].Length > 3000) throw new Exception("invalid request");
                var host = new Host();
                using (var runspace = RunspaceFactory.CreateRunspace(host)) {
                    runspace.Open();
                    var drive = new PSDriveInfo("Project", runspace.SessionStateProxy.Provider.Get("FileSystem")[0], Environment.CurrentDirectory, "Approved working directory", null);
                    runspace.SessionStateProxy.Drive.New(drive, "Global");
                    runspace.SessionStateProxy.Path.SetLocation("Project:\\");
                    using (var ps = PowerShell.Create()) {
                        ps.Runspace = runspace;
                        ps.AddScript(args[0]);
                        var results = new PSDataCollection<PSObject>();
                        results.DataAdded += delegate { foreach (var item in results.ReadAll()) output.WriteLine(item); };
                        bool hadErrors = false;
                        ps.Streams.Error.DataAdded += delegate { hadErrors = true; foreach (var item in ps.Streams.Error.ReadAll()) errors.WriteLine(item); };
                        ps.Streams.Warning.DataAdded += delegate { foreach (var item in ps.Streams.Warning.ReadAll()) errors.WriteLine(item); };
                        ps.Streams.Information.DataAdded += delegate { foreach (var item in ps.Streams.Information.ReadAll()) output.WriteLine(item.MessageData); };
                        var input = new PSDataCollection<PSObject>(); input.Complete();
                        ps.EndInvoke(ps.BeginInvoke<PSObject, PSObject>(input, results));
                        if (host.ExitCode != 0) return host.ExitCode;
                        if (hadErrors || ps.HadErrors) return 1;
                        if (!String.IsNullOrEmpty(args[1])) {
                            try {
                                if ((File.GetAttributes(args[1]) & FileAttributes.Directory) == 0)
                                    throw new IOException("Target is not a directory");
                            } catch (Exception e) {
                                errors.WriteLine("Directory verification failed within AppContainer for " + args[1] + ": " + e.Message);
                                return 1;
                            }
                        }
                        return 0;
                    }
                }
            } catch (Exception e) { errors.WriteLine(e.ToString()); return 1; }
        }
    }
}

