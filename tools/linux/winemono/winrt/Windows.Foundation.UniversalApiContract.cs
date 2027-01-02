// The Windows Runtime types that .NET Framework programs take from
// Windows.Foundation.UniversalApiContract, for Wine Mono, which has no
// Windows Runtime: without the assembly a program fails as soon as a method
// naming one of them runs (Affinity 3 quit right after its main window
// opened; Power BI Desktop could not make its first view).
// Built by tools/linux/winemono.sh into Mono's framework folder. Only the
// types and members programs were seen to import. The names are Windows',
// so a setter of a Windows Runtime property is "put_", not "set_".
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.CompilerServices;
using Windows.Foundation;

[assembly: System.Reflection.AssemblyVersion("10.0.0.0")]
// For programs that name them here and not in FoundationContract.
[assembly: TypeForwardedTo(typeof(AsyncStatus))]
[assembly: TypeForwardedTo(typeof(IAsyncInfo))]
[assembly: TypeForwardedTo(typeof(IAsyncOperation<>))]
[assembly: TypeForwardedTo(typeof(AsyncOperationCompletedHandler<>))]
[assembly: TypeForwardedTo(typeof(IAsyncOperationWithProgress<,>))]
[assembly: TypeForwardedTo(typeof(AsyncOperationProgressHandler<,>))]
[assembly: TypeForwardedTo(typeof(AsyncOperationWithProgressCompletedHandler<,>))]

// Operations that are over when they are handed out.
sealed class Done<T> : IAsyncOperation<T>
{
    readonly T result;
    readonly Exception error;
    AsyncOperationCompletedHandler<T> completed;
    public Done(T result) { this.result = result; }
    public Done(Exception error) { this.error = error; }
    public uint Id { get { return 1; } }
    public Exception ErrorCode { get { return error; } }
    public AsyncStatus Status { get { return error == null ? AsyncStatus.Completed : AsyncStatus.Error; } }
    public void Cancel() { }
    public void Close() { }
    public AsyncOperationCompletedHandler<T> Completed
    {
        get { return completed; }
        set { completed = value; if (value != null) value(this, Status); }
    }
    public T GetResults() { if (error != null) throw error; return result; }
}

sealed class Refused<T, P> : IAsyncOperationWithProgress<T, P>
{
    readonly Exception error = new NotSupportedException("packages cannot be changed here");
    AsyncOperationWithProgressCompletedHandler<T, P> completed;
    public uint Id { get { return 1; } }
    public Exception ErrorCode { get { return error; } }
    public AsyncStatus Status { get { return AsyncStatus.Error; } }
    public void Cancel() { }
    public void Close() { }
    public AsyncOperationProgressHandler<T, P> Progress { get; set; }
    public AsyncOperationWithProgressCompletedHandler<T, P> Completed
    {
        get { return completed; }
        set { completed = value; if (value != null) value(this, Status); }
    }
    public T GetResults() { throw error; }
}

namespace Windows.Foundation.Metadata
{
    // No Windows Runtime type or member is there to be used.
    public static class ApiInformation
    {
        public static bool IsTypePresent(string typeName) { return false; }
        public static bool IsMethodPresent(string typeName, string methodName) { return false; }
    }
}

namespace Windows.ApplicationModel
{
    public struct PackageVersion { public ushort Major, Minor, Build, Revision; }

    // Of a package installed by appinstaller: its folder is named
    // Name_version_architecture_resource_publisher.
    public sealed class PackageId
    {
        readonly string[] part;
        internal PackageId(string folder) { part = Path.GetFileName(folder).Split('_'); }
        public string FullName { get { return string.Join("_", part); } }
        public string FamilyName { get { return part[0] + "_" + part[part.Length - 1]; } }
        public PackageVersion Version
        {
            get
            {
                var v = new PackageVersion();
                global::System.Version n;
                if (part.Length > 1 && global::System.Version.TryParse(part[1], out n))
                {
                    v.Major = (ushort)n.Major;
                    v.Minor = (ushort)n.Minor;
                    v.Build = (ushort)Math.Max(n.Build, 0);
                    v.Revision = (ushort)Math.Max(n.Revision, 0);
                }
                return v;
            }
        }
    }

    public sealed class Package
    {
        readonly PackageId id;
        internal Package(string folder) { id = new PackageId(folder); }
        public PackageId Id { get { return id; } }
        public bool IsFramework { get { return false; } }
        public bool IsResourcePackage { get { return false; } }
    }
}

namespace Windows.Storage.FileProperties
{
    public sealed class StorageItemContentProperties
    {
        public IAsyncOperation<IDictionary<string, object>> RetrievePropertiesAsync(IEnumerable<string> propertiesToRetrieve)
        {
            return new Done<IDictionary<string, object>>(new Dictionary<string, object>());
        }
    }
}

namespace Windows.Storage
{
    public sealed class StorageFile
    {
        readonly string path;
        StorageFile(string path) { this.path = path; }
        public string Path { get { return path; } }
        public FileProperties.StorageItemContentProperties Properties { get { return new FileProperties.StorageItemContentProperties(); } }
        public static IAsyncOperation<StorageFile> GetFileFromPathAsync(string path)
        {
            return File.Exists(path) ? new Done<StorageFile>(new StorageFile(path))
                                     : new Done<StorageFile>(new FileNotFoundException(path));
        }
    }
}

namespace Windows.ApplicationModel.DataTransfer
{
    public static class SharedStorageAccessManager
    {
        public static IAsyncOperation<Windows.Storage.StorageFile> RedeemTokenForFileAsync(string token)
        {
            return new Done<Windows.Storage.StorageFile>(new NotSupportedException());
        }
    }
}

namespace Windows.System
{
    public sealed class LauncherOptions
    {
        public void put_TargetApplicationPackageFamilyName(string value) { }
    }

    public static class Launcher
    {
        public static IAsyncOperation<bool> LaunchUriAsync(Uri uri)
        {
            try { global::System.Diagnostics.Process.Start(uri.AbsoluteUri); }
            catch (Exception) { return new Done<bool>(false); }
            return new Done<bool>(true);
        }
        public static IAsyncOperation<bool> LaunchUriAsync(Uri uri, LauncherOptions options) { return LaunchUriAsync(uri); }
    }
}

namespace Windows.Management.Deployment
{
    public enum DeploymentOptions { None }
    public enum DeploymentProgressState { Queued, Processing }
    public struct DeploymentProgress { public DeploymentProgressState state; public uint percentage; }

    public sealed class DeploymentResult
    {
        public Guid ActivityId { get { return Guid.Empty; } }
        public Exception ExtendedErrorCode { get { return null; } }
    }

    public sealed class PackageManager
    {
        // The packages installed (.msix, by appinstaller) whose folder in
        // WindowsApps matches.
        static List<Windows.ApplicationModel.Package> Installed(string pattern)
        {
            var found = new List<Windows.ApplicationModel.Package>();
            string apps = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "WindowsApps");
            if (Directory.Exists(apps))
                foreach (string folder in Directory.GetDirectories(apps, pattern))
                    found.Add(new Windows.ApplicationModel.Package(folder));
            return found;
        }

        // A family is "Name_publisher".
        public IEnumerable<Windows.ApplicationModel.Package> FindPackagesForUser(string user, string family)
        {
            int i = family == null ? -1 : family.LastIndexOf('_');
            if (i <= 0) return new List<Windows.ApplicationModel.Package>();
            return Installed(family.Substring(0, i) + "_*__" + family.Substring(i + 1));
        }

        public IEnumerable<Windows.ApplicationModel.Package> FindPackagesForUser(string user, string name, string publisher)
        {
            return Installed(name + "_*");
        }

        // A program asking to add or remove a package of its own gets a
        // failed deployment, as where policy forbids it.
        public IAsyncOperationWithProgress<DeploymentResult, DeploymentProgress> AddPackageAsync(
            Uri package, IEnumerable<Uri> dependencies, DeploymentOptions options)
        {
            return new Refused<DeploymentResult, DeploymentProgress>();
        }

        public IAsyncOperationWithProgress<DeploymentResult, DeploymentProgress> RemovePackageAsync(string packageFullName)
        {
            return new Refused<DeploymentResult, DeploymentProgress>();
        }
    }
}
