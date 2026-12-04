// Draws the program's frames with Direct3D 12, into a swap chain of its
// window: two buffers, of which the screen shows one while the next frame is
// drawn into the other.
//
// Each frame:
//
// 1. Waits until DXGI can take another frame. With vertical sync, that's
//    once the last frame has gone to the screen, so there's one frame a
//    refresh.
// 2. Records the frame's commands in a command list: clear the back buffer
//    to a color.
// 3. Has the GPU run them, and presents the back buffer, which goes to the
//    screen at the next refresh, or at once without vertical sync.
// 4. Waits for the GPU to finish the frame, so the next frame can record its
//    commands into the same memory.

use std::mem::ManuallyDrop;

use windows_api_raw::*;
use windows_core::{Error, Interface, Result};

const BUFFER_COUNT: u32 = 2;

// DXGI's frame latency waitable object, and frames that tear without
// vertical sync.
const SWAP_CHAIN_FLAGS: u32 = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT as u32
    | DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING as u32;

pub struct Renderer {
    // Where the GPU's work goes, in order.
    queue: ID3D12CommandQueue,
    swap_chain: IDXGISwapChain3,
    // Signaled when DXGI can take another frame.
    frame_latency_waitable: HANDLE,
    // The swap chain's buffers, and a render target view of each, which the
    // clear goes through, in a descriptor heap.
    buffers: Vec<ID3D12Resource>,
    views: ID3D12DescriptorHeap,
    view_size: usize,
    // A frame's commands, which are recorded in the list, into the
    // allocator's memory.
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    // The GPU sets the fence to a value once it gets to it in the queue, so
    // the fence says when the GPU has finished everything before it.
    fence: ID3D12Fence,
    fence_value: u64,
    fence_event: HANDLE,
    vsync: bool,
    // Only with the debug layer.
    info_queue: Option<ID3D12InfoQueue>,
}

impl Renderer {
    pub fn new(window: HWND, vsync: bool) -> Result<Renderer> {
        unsafe {
            let debug = cfg!(debug_assertions) && enable_debug_layer();
            let factory: IDXGIFactory6 = CreateDXGIFactory2(0)?;
            // The GPU that the window's display is plugged into, so that its
            // frames go straight to the screen. Drawn by another GPU, every
            // frame would be copied to this one first.
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST as u32);
            let adapter = adapter_of_monitor(&factory, monitor)?;
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device)?;
            let device = device.ok_or_else(|| Error::new(E_FAIL, "There's no device."))?;
            let queue: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                    Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                    ..Default::default()
                })?;

            let description = DXGI_SWAP_CHAIN_DESC1 {
                // 0: as big as the window's client area, the whole display.
                Width: 0,
                Height: 0,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE(DXGI_USAGE_RENDER_TARGET_OUTPUT),
                BufferCount: BUFFER_COUNT,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: SWAP_CHAIN_FLAGS,
                ..Default::default()
            };
            let swap_chain: IDXGISwapChain3 = factory
                .CreateSwapChainForHwnd(&queue, window, &description, None, None)?
                .cast()?;
            // DXGI would otherwise watch the window's messages, and switch
            // the display's mode on Alt+Enter.
            factory
                .MakeWindowAssociation(
                    window,
                    (DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER) as u32,
                )
                .ok()?;
            // No frame waits behind another in DXGI's queue.
            swap_chain.SetMaximumFrameLatency(1).ok()?;
            let frame_latency_waitable = swap_chain.GetFrameLatencyWaitableObject();

            let views: ID3D12DescriptorHeap =
                device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: BUFFER_COUNT,
                    ..Default::default()
                })?;
            let view_size =
                device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
            let mut buffers = Vec::new();
            for index in 0..BUFFER_COUNT {
                let buffer: ID3D12Resource = swap_chain.GetBuffer(index)?;
                let view = D3D12_CPU_DESCRIPTOR_HANDLE {
                    ptr: views.GetCPUDescriptorHandleForHeapStart().ptr
                        + index as usize * view_size,
                };
                device.CreateRenderTargetView(&buffer, None, view);
                buffers.push(buffer);
            }

            let allocator: ID3D12CommandAllocator =
                device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
            // A list starts out recording, and every frame starts it again,
            // which it must be closed for.
            list.Close().ok()?;

            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let fence_event = CreateEventW(None, false, false, None);
            if fence_event.0.is_null() {
                return Err(Error::from_thread());
            }

            let info_queue = if debug { device.cast().ok() } else { None };
            Ok(Renderer {
                queue,
                swap_chain,
                frame_latency_waitable,
                buffers,
                views,
                view_size,
                allocator,
                list,
                fence,
                fence_value: 0,
                fence_event,
                vsync,
                info_queue,
            })
        }
    }

    // Draws a frame of one color, and presents it.
    pub fn draw_frame(&mut self, color: [f32; 4]) -> Result<()> {
        unsafe {
            // 1. At most a second, so that a signal that never comes can't
            //    hang the program.
            WaitForSingleObject(self.frame_latency_waitable, 1000);

            // 2. The back buffer goes from the state that the screen shows
            //    it in to the one that it's drawn in, and back.
            self.allocator.Reset().ok()?;
            self.list.Reset(&self.allocator, None).ok()?;
            let index = self.swap_chain.GetCurrentBackBufferIndex() as usize;
            let buffer = &self.buffers[index];
            let view = D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: self.views.GetCPUDescriptorHandleForHeapStart().ptr + index * self.view_size,
            };
            self.list.ResourceBarrier(&[transition(
                buffer,
                D3D12_RESOURCE_STATE_PRESENT,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            )]);
            self.list.ClearRenderTargetView(view, &color, &[]);
            self.list.ResourceBarrier(&[transition(
                buffer,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PRESENT,
            )]);
            self.list.Close().ok()?;

            // 3. A sync interval of 1 waits for the next refresh, and 0
            //    doesn't.
            self.queue.ExecuteCommandLists(&[Some(self.list.cast()?)]);
            let (sync_interval, flags) = if self.vsync {
                (1, 0)
            } else {
                (0, DXGI_PRESENT_ALLOW_TEARING)
            };
            self.swap_chain.Present(sync_interval, flags).ok()?;
        }

        // 4.
        self.wait_for_gpu()?;
        self.print_debug_messages();
        Ok(())
    }

    // Waits until the GPU has finished everything in the queue so far.
    fn wait_for_gpu(&mut self) -> Result<()> {
        unsafe {
            self.fence_value += 1;
            self.queue.Signal(&self.fence, self.fence_value).ok()?;
            if self.fence.GetCompletedValue() < self.fence_value {
                self.fence
                    .SetEventOnCompletion(self.fence_value, self.fence_event)
                    .ok()?;
                WaitForSingleObject(self.fence_event, INFINITE);
            }
        }
        Ok(())
    }

    // Writes what the debug layer says to standard error, which
    // RunInBackground's --debug-build saves.
    fn print_debug_messages(&self) {
        let Some(queue) = &self.info_queue else {
            return;
        };
        unsafe {
            for index in 0..queue.GetNumStoredMessagesAllowedByRetrievalFilter() {
                let mut length = 0;
                if queue.GetMessage(index, None, &mut length).is_err() || length == 0 {
                    continue;
                }
                // D3D12_MESSAGE is followed by its description, in one
                // allocation of `length` bytes, which u64s align.
                let mut bytes = vec![0u64; length.div_ceil(8)];
                let message = bytes.as_mut_ptr() as *mut D3D12_MESSAGE;
                if queue.GetMessage(index, Some(message), &mut length).is_err() {
                    continue;
                }
                let message = &*message;
                let text = std::slice::from_raw_parts(
                    message.pDescription as *const u8,
                    message.DescriptionByteLength.saturating_sub(1),
                );
                eprintln!("D3D12: {}", String::from_utf8_lossy(text));
            }
            queue.ClearStoredMessages();
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // The GPU must be done with the buffers before they go, however the
        // main loop ended.
        let _ = self.wait_for_gpu();
        // Like why a frame failed, which ended the main loop before the
        // frame could write them.
        self.print_debug_messages();
        unsafe {
            let _ = CloseHandle(self.fence_event);
            let _ = CloseHandle(self.frame_latency_waitable);
        }
    }
}

// The GPU that has the monitor as one of its outputs: the one that it's
// plugged into. Each GPU is an adapter, and each of its outputs a connector.
unsafe fn adapter_of_monitor(factory: &IDXGIFactory6, monitor: HMONITOR) -> Result<IDXGIAdapter> {
    unsafe {
        // Every adapter, in DXGI's usual order, until there are no more.
        let mut adapter_index = 0;
        while let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter>(
            adapter_index,
            DXGI_GPU_PREFERENCE_UNSPECIFIED,
        ) {
            // Every output of the adapter, until there are no more.
            let mut output_index = 0;
            let mut slot: Option<IDXGIOutput> = None;
            while adapter.EnumOutputs(output_index, &mut slot).is_ok()
                && let Some(output) = slot.take()
            {
                let mut description = DXGI_OUTPUT_DESC::default();
                output.GetDesc(&mut description).ok()?;
                if description.Monitor == monitor {
                    return Ok(adapter);
                }
                output_index += 1;
            }
            adapter_index += 1;
        }
        Err(Error::new(
            E_FAIL,
            "No GPU has the window's display as an output.",
        ))
    }
}

// Turns on the D3D12 debug layer, which checks how the program uses D3D12,
// and says what's wrong, if Windows' optional "Graphics Tools" feature is
// installed. Before the device is created.
unsafe fn enable_debug_layer() -> bool {
    unsafe {
        let mut debug: Option<ID3D12Debug> = None;
        if D3D12GetDebugInterface(&mut debug).is_ok()
            && let Some(debug) = debug
        {
            debug.EnableDebugLayer();
            return true;
        }
        false
    }
}

// A barrier that moves a resource from one state to another.
fn transition(
    resource: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // A copy of the pointer, which neither adds to the
                // resource's reference count nor, in ManuallyDrop, takes
                // from it.
                pResource: unsafe { std::mem::transmute_copy(resource) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}
