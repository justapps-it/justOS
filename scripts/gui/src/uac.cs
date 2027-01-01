// Temporary probe: the few Windows Runtime types Affinity imports, as plain
// .NET classes, to see how far it gets with them.
using System;
using System.Collections.Generic;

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
        // Every package asked for counts as installed: there is nothing to add.
        public IEnumerable<Windows.ApplicationModel.Package> FindPackagesForUser(string user, string family)
        {
            return new[] { new Windows.ApplicationModel.Package() };
        }
        public Windows.Foundation.IAsyncOperationWithProgress<DeploymentResult, DeploymentProgress> AddPackageAsync(
            Uri package, IEnumerable<Uri> dependencies, DeploymentOptions options)
        {
            throw new NotSupportedException();
        }
    }
}

static class Probe { static void Main() { } }
