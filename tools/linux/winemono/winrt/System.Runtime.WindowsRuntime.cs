// The part of .NET Framework's System.Runtime.WindowsRuntime that lets a
// program await a Windows Runtime operation, for Wine Mono. See
// Windows.Foundation.UniversalApiContract.cs.
using System.Runtime.CompilerServices;
using System.Threading.Tasks;
using Windows.Foundation;

[assembly: System.Reflection.AssemblyVersion("4.0.0.0")]

namespace System
{
    public static class WindowsRuntimeSystemExtensions
    {
        static void Finish<T>(TaskCompletionSource<T> task, IAsyncInfo operation, AsyncStatus status, Func<T> result)
        {
            if (status == AsyncStatus.Completed) task.TrySetResult(result());
            else if (status == AsyncStatus.Canceled) task.TrySetCanceled();
            else task.TrySetException(operation.ErrorCode);
        }

        public static Task<TResult> AsTask<TResult>(this IAsyncOperation<TResult> source)
        {
            var task = new TaskCompletionSource<TResult>();
            source.Completed = (o, status) => Finish(task, o, status, o.GetResults);
            return task.Task;
        }

        public static Task<TResult> AsTask<TResult, TProgress>(this IAsyncOperationWithProgress<TResult, TProgress> source,
            IProgress<TProgress> progress)
        {
            var task = new TaskCompletionSource<TResult>();
            if (progress != null) source.Progress = (o, p) => progress.Report(p);
            source.Completed = (o, status) => Finish(task, o, status, o.GetResults);
            return task.Task;
        }

        public static TaskAwaiter<TResult> GetAwaiter<TResult>(this IAsyncOperation<TResult> source)
        {
            return source.AsTask().GetAwaiter();
        }
    }
}
