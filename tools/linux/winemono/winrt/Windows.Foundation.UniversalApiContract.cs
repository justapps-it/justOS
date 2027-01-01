// The Windows Runtime types that .NET Framework programs take from
// Windows.Foundation.UniversalApiContract, for Wine Mono, which has no
// Windows Runtime: without the assembly a program quits as soon as a method
// naming one of them runs (Affinity 3, right after its main window opens).
// Built by tools/linux/winemono.sh into Mono's framework folder. Only the
// types and members programs were seen to import.
using System;
using System.Collections.Generic;
using System.IO;

[assembly: System.Reflection.AssemblyVersion("10.0.0.0")]

namespace Windows.Foundation
{
    public enum AsyncStatus { Started, Completed, Canceled, Error }
    public interface IAsyncInfo
    {
        uint Id { get; }
        Exception ErrorCode { get; }
        AsyncStatus Status { get; }
        void Cancel();
        void Close();
    }
    public delegate void AsyncOperationCompletedHandler<TResult>(IAsyncOperation<TResult> asyncInfo, AsyncStatus asyncStatus);
    public interface IAsyncOperation<TResult> : IAsyncInfo
    {
        AsyncOperationCompletedHandler<TResult> Completed { get; set; }
        TResult GetResults();
    }
    public delegate void AsyncOperationProgressHandler<TResult, TProgress>(IAsyncOperationWithProgress<TResult, TProgress> asyncInfo, TProgress progressInfo);
    public delegate void AsyncOperationWithProgressCompletedHandler<TResult, TProgress>(IAsyncOperationWithProgress<TResult, TProgress> asyncInfo, AsyncStatus asyncStatus);
    public interface IAsyncOperationWithProgress<TResult, TProgress> : IAsyncInfo
    {
        AsyncOperationProgressHandler<TResult, TProgress> Progress { get; set; }
        AsyncOperationWithProgressCompletedHandler<TResult, TProgress> Completed { get; set; }
        TResult GetResults();
    }
}

namespace Windows.ApplicationModel
{
    public sealed class Package { }
}

namespace Windows.Storage
{
    public sealed class StorageFile { public string Path { get { return ""; } } }
}

namespace Windows.ApplicationModel.DataTransfer
{
    public static class SharedStorageAccessManager
    {
        public static Windows.Foundation.IAsyncOperation<Windows.Storage.StorageFile> RedeemTokenForFileAsync(string token)
        {
            throw new NotSupportedException();
        }
    }
}

namespace Windows.Management.Deployment
{
    public enum DeploymentOptions { None }
    public enum DeploymentProgressState { Queued, Processing }
    public struct DeploymentProgress { public DeploymentProgressState state; public uint percentage; }
    public sealed class DeploymentResult { }
    public sealed class PackageManager
    {
        // The packages installed (.msix, by appinstaller) of one family,
        // "Name_publisher": folders of WindowsApps named
        // Name_version_architecture__publisher.
        public IEnumerable<Windows.ApplicationModel.Package> FindPackagesForUser(string user, string family)
        {
            var found = new List<Windows.ApplicationModel.Package>();
            int i = family == null ? -1 : family.LastIndexOf('_');
            string apps = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "WindowsApps");
            if (i > 0 && Directory.Exists(apps))
                foreach (string folder in Directory.GetDirectories(apps, family.Substring(0, i) + "_*__" + family.Substring(i + 1)))
                    found.Add(new Windows.ApplicationModel.Package());
            return found;
        }

        // A program asking to add a package of its own gets a failed
        // deployment, as where policy forbids it.
        public Windows.Foundation.IAsyncOperationWithProgress<DeploymentResult, DeploymentProgress> AddPackageAsync(
            Uri package, IEnumerable<Uri> dependencies, DeploymentOptions options)
        {
            return new Refused();
        }

        sealed class Refused : Windows.Foundation.IAsyncOperationWithProgress<DeploymentResult, DeploymentProgress>
        {
            Windows.Foundation.AsyncOperationWithProgressCompletedHandler<DeploymentResult, DeploymentProgress> completed;
            public uint Id { get { return 1; } }
            public Exception ErrorCode { get { return new NotSupportedException("packages cannot be added here"); } }
            public Windows.Foundation.AsyncStatus Status { get { return Windows.Foundation.AsyncStatus.Error; } }
            public void Cancel() { }
            public void Close() { }
            public Windows.Foundation.AsyncOperationProgressHandler<DeploymentResult, DeploymentProgress> Progress { get; set; }
            public Windows.Foundation.AsyncOperationWithProgressCompletedHandler<DeploymentResult, DeploymentProgress> Completed
            {
                get { return completed; }
                set { completed = value; if (value != null) value(this, Status); }
            }
            public DeploymentResult GetResults() { throw ErrorCode; }
        }
    }
}
