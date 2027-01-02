// The asynchronous operations of the Windows Runtime
// (Windows.Foundation.FoundationContract), for Wine Mono, which has no
// Windows Runtime. See Windows.Foundation.UniversalApiContract.cs.
using System;

[assembly: System.Reflection.AssemblyVersion("4.0.0.0")]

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
