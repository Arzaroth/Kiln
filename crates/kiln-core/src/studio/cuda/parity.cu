#include "kiln_pick.cu"
#include "src/kernels/cuda/sampler_greedy.cuh"
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <random>
#include <vector>

void check(cudaError_t result) {
    if (result != cudaSuccess) {
        fprintf(stderr, "%s\n", cudaGetErrorString(result));
        exit(1);
    }
}

void compare(int rows, int width) {
    std::mt19937 rng(42);
    std::vector<float> logits(rows * width);
    std::vector<int> expected(rows), actual(rows);
    for (int r = 0; r < rows; ++r) {
        auto row = logits.data() + r * width;
        for (int j = 0; j < width; ++j) row[j] = int(rng() % 1000) - 500;
        if (r == 1) std::fill_n(row, width, -INFINITY);
        if (r == 2) row[width - 1] = row[width / 2] = INFINITY;
        if (r == 3) row[0] = NAN;
        if (r == 4) std::fill_n(row, width, NAN);
        if (r == 5) row[width - 1] = 1000;
        float best = -INFINITY;
        for (int j = 0; j < width; ++j) {
            if (row[j] > best) {
                best = row[j];
                expected[r] = j;
            }
        }
    }
    float* device;
    int *scratch, *out;
    cudaStream_t stream;
    check(cudaStreamCreate(&stream));
    check(cudaMalloc(&device, logits.size() * sizeof(float)));
    check(cudaMalloc(&scratch, rows * parts * sizeof(int)));
    check(cudaMalloc(&out, rows * sizeof(int)));
    check(cudaMemcpy(device, logits.data(), logits.size() * sizeof(float), cudaMemcpyHostToDevice));
    for (bool custom : {false, true}) {
        check(cudaMemset(out, 0xff, rows * sizeof(int)));
        cudaGraph_t graph;
        cudaGraphExec_t exec;
        check(cudaStreamBeginCapture(stream, cudaStreamCaptureModeGlobal));
        if (custom) kiln_pick(device, rows, width, scratch, out, stream);
        else basalt::kernels::sampler_greedy_kernel<<<rows, 1024, 0, stream>>>(
            device, width, nullptr, 0, {}, 0, 0, out);
        check(cudaStreamEndCapture(stream, &graph));
        check(cudaGraphInstantiate(&exec, graph, 0));
        check(cudaGraphLaunch(exec, stream));
        check(cudaStreamSynchronize(stream));
        check(cudaMemcpy(actual.data(), out, rows * sizeof(int), cudaMemcpyDeviceToHost));
        if (actual != expected) {
            fprintf(stderr, "Mismatch at %d x %d, custom=%d\n", rows, width, custom);
            exit(1);
        }
        cudaEvent_t begin, end;
        check(cudaEventCreate(&begin));
        check(cudaEventCreate(&end));
        check(cudaEventRecord(begin, stream));
        for (int i = 0; i < 1000; ++i) check(cudaGraphLaunch(exec, stream));
        check(cudaEventRecord(end, stream));
        check(cudaEventSynchronize(end));
        float ms;
        check(cudaEventElapsedTime(&ms, begin, end));
        printf("%d x %d %s %.3f us\n", rows, width, custom ? "Kiln" : "stock", ms);
        check(cudaEventDestroy(begin));
        check(cudaEventDestroy(end));
        check(cudaGraphExecDestroy(exec));
        check(cudaGraphDestroy(graph));
    }
    check(cudaFree(device));
    check(cudaFree(scratch));
    check(cudaFree(out));
    check(cudaStreamDestroy(stream));
}

int main() {
    for (int width : {1, 257, 16385, 248320}) compare(8, width);
    for (int rows : {1, 4, 16, 32}) compare(rows, 248320);
}
